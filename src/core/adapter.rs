use std::collections::HashMap;
use std::io;

use super::model::{self, *};
use super::seeds::{DESIGN_CANVAS, configured_room, seed_styles, seed_templates};
use super::storage::invalid_data;
use super::{Content, Cue, Item, Layout, Presentation, Room, SlideBackground, unique_id};

pub(super) fn empty_state() -> State {
    State {
        schema_version: SCHEMA_VERSION,
        content: ContentLibrary {
            playlists: Vec::new(),
            items: Vec::new(),
            templates: seed_templates(),
            styles: seed_styles(),
        },
        room: configured_room(Room::default()),
        last_opened_playlist: None,
    }
}

pub(super) fn open_playlist(library: &ContentLibrary, playlist: &Playlist) -> Presentation {
    let items = library
        .items
        .iter()
        .map(|item| (&item.id, item))
        .collect::<HashMap<_, _>>();
    Presentation {
        id: playlist.id.as_str().to_owned(),
        title: playlist.title.clone(),
        items: playlist
            .occurrences
            .iter()
            .map(|entry| {
                // The store validates references before exposing a playlist to the operator.
                let record = items[&entry.item_id];
                let slides = entry
                    .arrangement
                    .as_ref()
                    .map_or(record.content.slides(), |local| &local.slides);
                operator_item(
                    record,
                    entry.id.clone(),
                    entry.arrangement.is_some(),
                    slides,
                )
            })
            .collect(),
    }
}

pub(super) fn library_item_for_operator(record: &LibraryItem) -> Item {
    operator_item(
        record,
        OccurrenceId::new(unique_id()),
        false,
        record.content.slides(),
    )
}

fn operator_item(
    record: &LibraryItem,
    occurrence_id: OccurrenceId,
    detached: bool,
    slides: &[Slide],
) -> Item {
    Item {
        library_id: record.id.clone(),
        occurrence_id,
        detached,
        title: record.title.clone(),
        cues: slides.iter().map(operator_cue).collect(),
        original: raw_lyrics(&record.content).map(str::to_owned),
        credits: record.credits.clone(),
        chords: record.chords.clone(),
    }
}

pub(super) fn save_playlist(state: &mut State, presentation: &mut Presentation) -> io::Result<()> {
    let library = &mut state.content;
    let previous = library
        .playlists
        .iter()
        .position(|playlist| playlist.id.as_str() == presentation.id);
    let mut uses = HashMap::new();
    for item_id in library
        .playlists
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != previous)
        .flat_map(|(_, playlist)| {
            playlist
                .occurrences
                .iter()
                .map(|entry| entry.item_id.clone())
        })
        .chain(
            presentation
                .items
                .iter()
                .map(|item| item.library_id.clone()),
        )
    {
        *uses.entry(item_id).or_insert(0) += 1;
    }
    let previous = previous.map(|index| library.playlists.remove(index));
    let previous_entries = previous
        .as_ref()
        .into_iter()
        .flat_map(|playlist| &playlist.occurrences)
        .map(|entry| (&entry.id, entry))
        .collect::<HashMap<_, _>>();

    let mut occurrences = Vec::with_capacity(presentation.items.len());
    for item in &mut presentation.items {
        let prior = previous_entries
            .get(&item.occurrence_id)
            .and_then(|entry| entry.arrangement.as_ref());
        let existing = library
            .items
            .iter()
            .position(|record| record.id == item.library_id);
        let arrangement = if let Some(index) = existing {
            let record = &library.items[index];
            let base = record.content.slides();
            let same_cues = item.cues.len() == base.len()
                && item
                    .cues
                    .iter()
                    .zip(base)
                    .all(|(cue, slide)| *cue == operator_cue(slide));
            let metadata_changed = (
                item.title.as_str(),
                item.original.as_deref(),
                &item.credits,
                &item.chords,
            ) != (
                record.title.as_str(),
                raw_lyrics(&record.content),
                &record.credits,
                &record.chords,
            );
            let slides = || {
                store_slides(
                    &item.cues,
                    prior
                        .map(|value| value.slides.as_slice())
                        .unwrap_or_default(),
                    base,
                )
            };
            if metadata_changed {
                let slides = slides();
                let arrangement = item.detached.then(|| Arrangement {
                    slides: slides.clone(),
                });
                if uses[&item.library_id] > 1 {
                    // The existing editor edits a service entry. Keep other users of this item intact.
                    item.library_id = LibraryItemId::new(unique_id());
                    library.items.push(library_item(item, slides));
                } else {
                    library.items[index] = library_item(item, slides);
                }
                arrangement
            } else if item.detached || !same_cues {
                Some(Arrangement { slides: slides() })
            } else {
                None
            }
        } else {
            let slides = store_slides(&item.cues, &[], &[]);
            let arrangement = item.detached.then(|| Arrangement {
                slides: slides.clone(),
            });
            library.items.push(library_item(item, slides));
            arrangement
        };
        item.detached = arrangement.is_some();
        occurrences.push(Occurrence {
            id: item.occurrence_id.clone(),
            item_id: item.library_id.clone(),
            arrangement,
        });
    }
    library.playlists.insert(
        0,
        Playlist {
            id: PlaylistId::new(&presentation.id),
            title: presentation.title.clone(),
            occurrences,
        },
    );
    Ok(())
}

fn raw_lyrics(content: &LibraryContent) -> Option<&str> {
    match content {
        LibraryContent::Song { raw_lyrics, .. } => Some(raw_lyrics),
        _ => None,
    }
}

fn library_item(item: &Item, mut slides: Vec<Slide>) -> LibraryItem {
    let content = if let Some(raw_lyrics) = &item.original {
        LibraryContent::Song {
            raw_lyrics: raw_lyrics.clone(),
            slides,
        }
    } else {
        match slides.as_slice() {
            [
                Slide {
                    intent: SlideIntent::Media { .. },
                    ..
                },
            ] => LibraryContent::Media {
                slide: slides.remove(0),
            },
            [
                Slide {
                    intent: SlideIntent::Countdown { .. },
                    ..
                },
            ] => LibraryContent::Timer {
                slide: slides.remove(0),
            },
            [first, rest @ ..]
                if std::iter::once(first).chain(rest).all(|slide| {
                    matches!(
                        slide.intent,
                        SlideIntent::Slide {
                            scripture: Some(_),
                            ..
                        }
                    )
                }) =>
            {
                LibraryContent::Scripture { slides }
            }
            _ => LibraryContent::Presentation { slides },
        }
    };
    LibraryItem {
        id: item.library_id.clone(),
        title: item.title.clone(),
        credits: item.credits.clone(),
        chords: item.chords.clone(),
        content,
    }
}

fn store_slides(cues: &[Cue], local: &[Slide], base: &[Slide]) -> Vec<Slide> {
    let prior = base
        .iter()
        .chain(local)
        .map(|slide| (&slide.id, slide))
        .collect::<HashMap<_, _>>();
    cues.iter()
        .map(|cue| {
            if let Some(previous) = prior.get(&cue.id) {
                let mut slide = (*previous).clone();
                slide.label.clone_from(&cue.label);
                if cue.content != operator_content(&slide.intent) {
                    slide.intent = slide_intent(&cue.content);
                }
                slide
            } else {
                Slide {
                    id: cue.id.clone(),
                    label: cue.label.clone(),
                    canvas: DESIGN_CANVAS,
                    elements: Vec::new(),
                    intent: slide_intent(&cue.content),
                }
            }
        })
        .collect()
}

fn slide_intent(content: &Content) -> SlideIntent {
    match content {
        Content::Text { text, reference } => SlideIntent::Slide {
            body: Some(text.clone()),
            scripture: reference.as_ref().map(|reference| {
                let edition = reference
                    .rsplit_once(" · ")
                    .filter(|&(_, suffix)| suffix == crate::scripture::TRANSLATION)
                    .map(|(_, suffix)| suffix.to_owned());
                ScriptureReference {
                    reference: reference.clone(),
                    edition,
                }
            }),
        },
        Content::Image { path } => SlideIntent::Media {
            source: MediaSource {
                path: path.clone(),
                kind: MediaKind::Image,
            },
        },
        Content::Video { path } => SlideIntent::Media {
            source: MediaSource {
                path: path.clone(),
                kind: MediaKind::Video,
            },
        },
        Content::Countdown { seconds } => SlideIntent::Countdown { seconds: *seconds },
        Content::Blank => SlideIntent::Blank,
        Content::Overlay { text, subtitle } => SlideIntent::Overlay {
            text: text.clone(),
            subtitle: subtitle.clone(),
        },
    }
}

fn operator_cue(slide: &Slide) -> Cue {
    Cue {
        id: slide.id.clone(),
        label: slide.label.clone(),
        content: operator_content(&slide.intent),
        canvas: slide.canvas,
        backgrounds: slide
            .elements
            .iter()
            .filter(|element| {
                let bounds = element.bounds;
                element.layer == Layer::Background
                    && element.opacity > 0.0
                    && bounds.x <= 0.0
                    && bounds.y <= 0.0
                    && bounds.x + bounds.width >= slide.canvas.width as f32
                    && bounds.y + bounds.height >= slide.canvas.height as f32
            })
            .filter_map(|element| match &element.content {
                ElementContent::Shape {
                    shape: Shape::Rectangle,
                    fill,
                } => {
                    let mut color = *fill;
                    color[3] = (f32::from(color[3]) * element.opacity).round() as u8;
                    Some(SlideBackground::Color(color))
                }
                ElementContent::Image { path, fit } => Some(SlideBackground::Image {
                    path: path.clone(),
                    fit: *fit,
                    opacity: (element.opacity * 255.0).round() as u8,
                }),
                _ => None,
            })
            .collect(),
    }
}

fn operator_content(intent: &SlideIntent) -> Content {
    match intent {
        SlideIntent::Slide { body, scripture } => Content::Text {
            text: body.clone().unwrap_or_default(),
            reference: scripture
                .as_ref()
                .map(|reference| reference.reference.clone()),
        },
        SlideIntent::Media { source } => match source.kind {
            MediaKind::Image => Content::Image {
                path: source.path.clone(),
            },
            MediaKind::Video => Content::Video {
                path: source.path.clone(),
            },
        },
        SlideIntent::Countdown { seconds } => Content::Countdown { seconds: *seconds },
        SlideIntent::Blank => Content::Blank,
        SlideIntent::Overlay { text, subtitle } => Content::Overlay {
            text: text.clone(),
            subtitle: subtitle.clone(),
        },
    }
}

pub(super) fn open_room(state: &State) -> io::Result<Room> {
    let (projector, browser) = default_outputs(&state.room)?;
    let (OutputTransport::PhysicalDisplay { monitor_id }, OutputTransport::BrowserOutput { port }) =
        (&projector.transport, &browser.transport)
    else {
        return Err(invalid_data(
            "The room's projector or Browser Output has the wrong transport",
        ));
    };
    let layout = |output: &Output| {
        let style = state
            .content
            .styles
            .iter()
            .find(|style| style.id == output.style_id);
        match style.map(|style| style.default_template.as_str()) {
            Some("builtin/template/lower-third") => Layout::LowerThird,
            _ => Layout::Fullscreen,
        }
    };
    Ok(Room {
        name: state.room.name.clone(),
        projector_monitor: monitor_id.clone(),
        projector_layout: layout(projector),
        obs_layout: layout(browser),
        obs_port: *port,
    })
}

pub(super) fn save_room(state: &mut State, room: &Room) -> io::Result<()> {
    let previous = open_room(state)?;
    let configured = configured_room(room.clone());
    state.room.name = configured.name;
    for (configured, layout_changed) in configured.outputs.into_iter().zip([
        room.projector_layout != previous.projector_layout,
        room.obs_layout != previous.obs_layout,
    ]) {
        let output = state
            .room
            .outputs
            .iter_mut()
            .find(|output| output.id == configured.id)
            .ok_or_else(|| {
                invalid_data(format!(
                    "Missing configured output {}",
                    configured.id.as_str()
                ))
            })?;
        output.transport = configured.transport;
        if layout_changed {
            output.style_id = configured.style_id;
        }
    }
    Ok(())
}

fn default_outputs(room: &model::Room) -> io::Result<(&Output, &Output)> {
    let find = |id: &str| {
        room.outputs
            .iter()
            .find(|output| output.id.as_str() == id)
            .ok_or_else(|| invalid_data(format!("Missing configured output {id}")))
    };
    Ok((
        find("builtin/output/projector")?,
        find("builtin/output/browser")?,
    ))
}
