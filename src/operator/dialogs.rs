use std::collections::HashSet;

use eframe::egui::{
    self, Button, ComboBox, Context, DragValue, Id, Key, Modal, RichText, ScrollArea, TextEdit, Ui,
};

use crate::core::{Content, Item, Layout, Presentation};
use crate::outputs;
use crate::scripture;

use super::theme::{ACCENT, ATTENTION, DIVIDER, INSET, PANEL, card, primary, secondary};
use super::{Operator, cue_excerpt, output_thumbnail};

pub(super) enum Dialog {
    Presentation(NewPresentation),
    Song(SongEditor),
    Scripture(ScriptureEditor),
    Item(NewItem),
    Remove(usize),
    Outputs,
}

impl Dialog {
    pub(super) fn scripture(quick: bool) -> Self {
        Self::Scripture(ScriptureEditor {
            quick,
            focus: true,
            ..ScriptureEditor::default()
        })
    }

    pub(super) fn item(kind: ItemEditor) -> Self {
        Self::Item(NewItem {
            kind,
            title: String::new(),
            body: String::new(),
            subtitle: String::new(),
            seconds: 300,
            focus: true,
        })
    }
}

pub(super) struct NewPresentation {
    title: String,
    source: Option<Presentation>,
    focus: bool,
}

impl NewPresentation {
    pub(super) fn empty() -> Self {
        Self {
            title: String::new(),
            source: None,
            focus: true,
        }
    }

    pub(super) fn duplicate(source: &Presentation) -> Self {
        Self {
            title: format!("{} (Copy)", source.title),
            source: Some(source.clone()),
            focus: true,
        }
    }
}

pub(super) struct SongEditor {
    title: String,
    original: String,
    parsed: Item,
    edit_index: Option<usize>,
    focus: bool,
}

impl Default for SongEditor {
    fn default() -> Self {
        Self {
            title: String::new(),
            original: String::new(),
            parsed: Item::song("", ""),
            edit_index: None,
            focus: true,
        }
    }
}

impl SongEditor {
    pub(super) fn edit(index: usize, item: &Item) -> Self {
        Self {
            title: item.title.clone(),
            original: item.original.clone().unwrap_or_default(),
            parsed: item.clone(),
            edit_index: Some(index),
            focus: true,
        }
    }

    fn refresh(&mut self) {
        self.parsed = Item::song(self.title.trim(), self.original.clone());
        if self.parsed.title.is_empty() {
            self.parsed.title = self
                .parsed
                .cues
                .first()
                .map(|cue| cue_excerpt(cue).chars().take(70).collect())
                .unwrap_or_else(|| "Untitled song".to_owned());
        }
    }
}

#[derive(Default)]
pub(super) struct ScriptureEditor {
    query: String,
    result: Option<Result<Item, String>>,
    selected: usize,
    quick: bool,
    focus: bool,
}

pub(super) enum ItemEditor {
    Text,
    Countdown,
    Announcement,
    Speaker,
}

pub(super) struct NewItem {
    kind: ItemEditor,
    title: String,
    body: String,
    subtitle: String,
    seconds: u32,
    focus: bool,
}

impl Operator {
    pub(super) fn show_dialog(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let (id, width): (&str, f32) = match &dialog {
            Dialog::Presentation(_) => ("presentation-editor", 365.0),
            Dialog::Song(_) => ("song-editor", 658.0),
            Dialog::Scripture(_) => ("scripture-editor", 515.0),
            Dialog::Item(_) => ("item-editor", 425.0),
            Dialog::Remove(_) => ("remove-item", 365.0),
            Dialog::Outputs => ("room-outputs", 655.0),
        };
        let response = Modal::new(Id::new(id))
            .frame(card(PANEL, DIVIDER, 18))
            .show(ctx, |ui| {
                ui.set_width(width.min((ctx.content_rect().width() - 62.0).max(220.0)));
                match &mut dialog {
                    Dialog::Presentation(draft) => self.presentation_dialog(ui, draft),
                    Dialog::Song(draft) => self.song_dialog(ui, draft),
                    Dialog::Scripture(draft) => self.scripture_dialog(ui, draft),
                    Dialog::Item(draft) => self.item_dialog(ui, draft),
                    Dialog::Remove(index) => self.remove_dialog(ui, *index),
                    Dialog::Outputs => self.outputs_dialog(ui),
                }
            });
        if !response.inner
            && !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.dialog = Some(dialog);
        }
    }

    fn presentation_dialog(&mut self, ui: &mut Ui, draft: &mut NewPresentation) -> bool {
        let (heading, action) = if draft.source.is_some() {
            ("Duplicate Presentation", "Duplicate")
        } else {
            ("New Presentation", "Create")
        };
        ui.heading(heading);
        ui.label("Presentation name");
        let field = ui.add(
            TextEdit::singleline(&mut draft.title)
                .hint_text("Sunday service")
                .desired_width(f32::INFINITY),
        );
        focus_first(&field, &mut draft.focus);
        let submit = enter_pressed(ui, &field);
        let valid = !draft.title.trim().is_empty();
        let (commit, cancel) = dialog_actions(ui, action, valid);
        if (commit || (submit && valid)) && self.save_presentation() {
            let title = draft.title.trim();
            let presentation = match &draft.source {
                Some(source) => source.duplicate(title),
                None => Presentation::new(title),
            };
            self.open(presentation);
            self.dirty_presentation = true;
            self.save_presentation();
            return true;
        }
        cancel
    }

    fn song_dialog(&mut self, ui: &mut Ui, draft: &mut SongEditor) -> bool {
        let editing = draft.edit_index.is_some();
        ui.heading(if editing { "Edit lyrics" } else { "Add Song" });
        if !editing {
            ui.menu_button("Use a saved song", |ui| {
                let mut seen = HashSet::new();
                let mut selection = None;
                ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                    for item in self.recent.iter().flat_map(|service| &service.items) {
                        if let Some(original) = &item.original
                            && seen.insert((&item.title, original))
                            && ui.button(&item.title).clicked()
                        {
                            selection = Some(item);
                        }
                    }
                });
                if seen.is_empty() {
                    secondary(ui, "Songs from saved presentations will appear here.");
                }
                if let Some(item) = selection {
                    draft.title.clone_from(&item.title);
                    draft.original = item.original.clone().unwrap_or_default();
                    draft.parsed = item.clone();
                    ui.close();
                }
            });
        }
        let mut changed = false;
        ui.columns(2, |columns| {
            let input = &mut columns[0];
            input.label("Song title");
            changed |= input
                .add(
                    TextEdit::singleline(&mut draft.title)
                        .desired_width(f32::INFINITY)
                        .hint_text("Optional"),
                )
                .changed();
            input.label("Paste Lyrics");
            let response = ScrollArea::vertical()
                .id_salt("raw-lyrics")
                .max_height(235.0)
                .auto_shrink([false, true])
                .show(input, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut draft.original)
                            .hint_text("[Verse 1]\nPaste your original lyrics here")
                            .desired_width(f32::INFINITY)
                            .desired_rows(11),
                    )
                })
                .inner;
            changed |= response.changed();
            focus_first(&response, &mut draft.focus);
            if changed {
                draft.refresh();
            }
            let preview = &mut columns[1];
            preview.label(RichText::new("Cleaned lyrics").strong());
            let width = preview.available_width();
            card(INSET, DIVIDER, 8).show(preview, |ui| {
                ui.set_width((width - 18.0).max(60.0));
                ScrollArea::vertical()
                    .id_salt("cleaned-lyrics")
                    .max_height(270.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if draft.parsed.cues.is_empty() {
                            secondary(ui, "Song sections will appear here as you paste.");
                        }
                        for cue in &draft.parsed.cues {
                            ui.label(RichText::new(&cue.label).color(ACCENT).strong());
                            if let Content::Text { text, .. } = &cue.content {
                                ui.label(text);
                            }
                            ui.add_space(6.0);
                        }
                        if !draft.parsed.credits.is_empty() {
                            ui.label(RichText::new("Credits").strong());
                            for line in &draft.parsed.credits {
                                secondary(ui, line);
                            }
                        }
                        if !draft.parsed.chords.is_empty() {
                            ui.label(RichText::new("Chords").strong());
                            for line in &draft.parsed.chords {
                                secondary(ui, line);
                            }
                        }
                    });
            });
        });
        let button = if editing { "Save song" } else { "Add Song" };
        let (commit, cancel) = dialog_actions(ui, button, !draft.parsed.cues.is_empty());
        if commit {
            let item = draft.parsed.clone();
            if let Some(index) = draft.edit_index {
                self.replace_item(index, item);
            } else {
                self.add_item(item);
            }
            return true;
        }
        cancel
    }

    fn scripture_dialog(&mut self, ui: &mut Ui, draft: &mut ScriptureEditor) -> bool {
        ui.heading(if draft.quick {
            "Quick Scripture"
        } else {
            "Scripture"
        });
        secondary(ui, "World English Bible, Protestant Edition · offline");
        ui.label("Book, chapter and verse");
        let (search, enter) = ui
            .horizontal(|ui| {
                let field = ui.add(
                    TextEdit::singleline(&mut draft.query)
                        .hint_text("John 3:16–18")
                        .desired_width((ui.available_width() - 90.0).max(100.0)),
                );
                let enter = enter_pressed(ui, &field);
                if field.changed() {
                    draft.result = None;
                }
                focus_first(&field, &mut draft.focus);
                let search = ui
                    .add_enabled(!draft.query.trim().is_empty(), Button::new("Look up"))
                    .clicked();
                (search, enter)
            })
            .inner;
        if (search || enter) && !draft.query.trim().is_empty() {
            draft.result = Some(scripture::lookup(&draft.query));
            draft.selected = 0;
        }
        match &draft.result {
            Some(Ok(item)) => {
                ScrollArea::vertical()
                    .id_salt("scripture-results")
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (index, cue) in item.cues.iter().enumerate() {
                            if draft.quick {
                                ui.radio_value(&mut draft.selected, index, &cue.label);
                            } else {
                                ui.label(RichText::new(&cue.label).strong());
                            }
                            if let Content::Text { text, .. } = &cue.content {
                                ui.label(text);
                            }
                            ui.add_space(6.0);
                        }
                    });
            }
            Some(Err(error)) => {
                ui.label(RichText::new(error).color(ATTENTION));
            }
            None => {}
        }
        let valid = matches!(&draft.result, Some(Ok(item)) if !item.cues.is_empty());
        let button = if draft.quick {
            "Send to Preview"
        } else {
            "Add Scripture"
        };
        let (commit, cancel) = dialog_actions(ui, button, valid);
        if commit && let Some(Ok(item)) = draft.result.take() {
            if draft.quick {
                self.stage_quick(item, draft.selected);
            } else {
                self.add_item(item);
            }
            return true;
        }
        cancel
    }

    fn item_dialog(&mut self, ui: &mut Ui, draft: &mut NewItem) -> bool {
        let heading = match draft.kind {
            ItemEditor::Text => "Text slide",
            ItemEditor::Countdown => "Countdown",
            ItemEditor::Announcement => "Announcement overlay",
            ItemEditor::Speaker => "Speaker name overlay",
        };
        ui.heading(heading);
        let input_label = match draft.kind {
            ItemEditor::Speaker => "Speaker name",
            ItemEditor::Text | ItemEditor::Countdown | ItemEditor::Announcement => "Title",
        };
        ui.label(input_label);
        let field = ui.add(TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));
        focus_first(&field, &mut draft.focus);
        let content = match draft.kind {
            ItemEditor::Text => {
                ui.label("Slide text");
                ui.add(
                    TextEdit::multiline(&mut draft.body)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                Content::Text {
                    text: draft.body.trim().to_owned(),
                    reference: None,
                }
            }
            ItemEditor::Countdown => {
                ui.horizontal(|ui| {
                    ui.label("Duration");
                    ui.add(
                        DragValue::new(&mut draft.seconds)
                            .range(1..=86_400)
                            .suffix(" seconds"),
                    );
                });
                Content::Countdown {
                    seconds: draft.seconds,
                }
            }
            ItemEditor::Announcement | ItemEditor::Speaker => {
                let sublabel = match draft.kind {
                    ItemEditor::Speaker => "Role or subtitle (optional)",
                    _ => "Details (optional)",
                };
                ui.label(sublabel);
                ui.add(TextEdit::singleline(&mut draft.subtitle).desired_width(f32::INFINITY));
                Content::Overlay {
                    text: draft.title.trim().to_owned(),
                    subtitle: draft.subtitle.trim().to_owned(),
                }
            }
        };
        let valid = !draft.title.trim().is_empty()
            && (!matches!(draft.kind, ItemEditor::Text) || !draft.body.trim().is_empty());
        let (commit, cancel) = dialog_actions(ui, "Add to service", valid);
        if commit {
            self.add_item(Item::single(draft.title.trim(), content));
            return true;
        }
        cancel
    }

    fn remove_dialog(&mut self, ui: &mut Ui, index: usize) -> bool {
        let Some(item) = self
            .presentation
            .as_ref()
            .and_then(|presentation| presentation.items.get(index))
        else {
            return true;
        };
        ui.heading("Remove from service?");
        ui.label(&item.title);
        let (remove, cancel) = dialog_actions(ui, "Remove", true);
        if remove {
            self.remove_item(index);
        }
        remove || cancel
    }

    fn outputs_dialog(&mut self, ui: &mut Ui) -> bool {
        ui.heading("Outputs");
        ui.horizontal(|ui| {
            ui.label("Room");
            self.dirty_room |= ui
                .add(TextEdit::singleline(&mut self.room.name).desired_width(265.0))
                .changed();
        });
        ui.separator();
        ui.columns(2, |columns| {
            let projector = &mut columns[0];
            projector.label(RichText::new("Projector").strong());
            secondary(projector, self.outputs.projector_status());
            let projector_live = self.outputs.projector_open();
            output_thumbnail(
                projector,
                self.session.live.as_ref().filter(|_| projector_live),
                self.session
                    .live_overlay
                    .as_ref()
                    .filter(|_| projector_live),
                self.room.projector_layout,
                false,
            );
            let selected = self
                .monitors
                .iter()
                .find(|monitor| self.room.projector_monitor.as_ref() == Some(&monitor.id));
            let monitor_label = selected.map_or_else(
                || {
                    if self.room.projector_monitor.is_some() {
                        "Saved display unavailable"
                    } else {
                        "Choose a display"
                    }
                },
                |monitor| monitor.label.as_str(),
            );
            let available = selected.is_some();
            let before = self.room.projector_monitor.clone();
            projector.add_enabled_ui(!self.session.rehearsal, |ui| {
                ComboBox::from_id_salt("projector-monitor")
                    .selected_text(monitor_label)
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for monitor in &self.monitors {
                            ui.selectable_value(
                                &mut self.room.projector_monitor,
                                Some(monitor.id.clone()),
                                &monitor.label,
                            );
                        }
                    });
                self.dirty_room |= layout(ui, "projector-layout", &mut self.room.projector_layout);
            });
            let changed = self.room.projector_monitor != before;
            if changed {
                self.dirty_room = true;
                self.outputs.set_projector_open(false);
            }
            projector.horizontal_wrapped(|ui| {
                let is_open = self.outputs.projector_open();
                if ui
                    .add_enabled(
                        (available && !changed) && !self.session.rehearsal,
                        Button::new(if is_open {
                            "Close projector"
                        } else {
                            "Open projector"
                        }),
                    )
                    .clicked()
                {
                    self.outputs.set_projector_open(!is_open);
                }
                if ui.button("Refresh displays").clicked() {
                    self.monitors = outputs::monitors();
                }
            });
            let obs = &mut columns[1];
            obs.label(RichText::new("OBS Browser Source").strong());
            secondary(obs, self.outputs.obs_status());
            let obs_live = !self.session.obs_clear && self.outputs.obs_url().is_some();
            let obs_cue = self.session.live.as_ref().filter(|cue| {
                obs_live
                    && match cue.content {
                        Content::Image { .. } | Content::Video { .. } => {
                            self.room.obs_layout == Layout::Fullscreen
                        }
                        Content::Text { .. } | Content::Countdown { .. } => true,
                        Content::Blank | Content::Overlay { .. } => false,
                    }
            });
            output_thumbnail(
                obs,
                obs_cue,
                self.session.live_overlay.as_ref().filter(|_| obs_live),
                self.room.obs_layout,
                true,
            );
            if let Some(url) = self.outputs.obs_url() {
                obs.label(RichText::new(&url).monospace());
                if obs.button("Copy OBS URL").clicked() {
                    obs.ctx().copy_text(url);
                }
            }
            obs.add_enabled_ui(!self.session.rehearsal, |ui| {
                self.dirty_room |= layout(ui, "obs-layout", &mut self.room.obs_layout);
                if self.session.obs_clear {
                    if ui.button("Restore OBS").clicked() {
                        self.session.restore_obs();
                    }
                } else if ui.button("Clear OBS").clicked() {
                    self.session.clear_obs();
                }
            });
        });
        ui.separator();
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(ATTENTION));
        } else {
            secondary(
                ui,
                if self.dirty_room {
                    "Unsaved room settings"
                } else {
                    "Room settings saved locally"
                },
            );
        }
        if self.session.rehearsal {
            secondary(ui, "Live output controls are paused during rehearsal.");
        }
        let (save, done) = dialog_actions(ui, "Save room", !self.room.name.trim().is_empty());
        if save {
            self.save_room();
        }
        done
    }
}

fn dialog_actions(ui: &mut Ui, action: &str, enabled: bool) -> (bool, bool) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let commit = primary(ui, action, enabled).clicked();
        let close_label = if action == "Save room" {
            "Done"
        } else {
            "Cancel"
        };
        let cancel = ui.button(close_label).clicked();
        (commit, cancel)
    })
    .inner
}

fn focus_first(response: &egui::Response, focus: &mut bool) {
    if *focus {
        response.request_focus();
        *focus = false;
    }
}

fn enter_pressed(ui: &Ui, response: &egui::Response) -> bool {
    (response.has_focus() || response.lost_focus())
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Enter))
}

fn layout(ui: &mut Ui, id: &str, layout: &mut Layout) -> bool {
    let previous = *layout;
    ui.horizontal(|ui| {
        ui.label("Layout");
        ComboBox::from_id_salt(id)
            .selected_text(layout_name(*layout))
            .show_ui(ui, |ui| {
                for value in [Layout::Fullscreen, Layout::LowerThird] {
                    ui.selectable_value(layout, value, layout_name(value));
                }
            });
    });
    previous != *layout
}

fn layout_name(layout: Layout) -> &'static str {
    match layout {
        Layout::Fullscreen => "Full screen",
        Layout::LowerThird => "Lower third",
    }
}
