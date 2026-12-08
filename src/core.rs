mod adapter;
mod model;
mod seeds;
mod storage;

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub use model::ImageFit;
use model::{LibraryItemId, OccurrenceId, SlideId};
pub use storage::Store;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Presentation {
    pub id: String,
    pub title: String,
    pub items: Vec<Item>,
}

impl Presentation {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: unique_id(),
            title: title.into(),
            items: Vec::new(),
        }
    }

    pub fn duplicate(&self, title: impl Into<String>) -> Self {
        Self {
            id: unique_id(),
            title: title.into(),
            items: self
                .items
                .iter()
                .cloned()
                .map(Item::new_occurrence)
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    library_id: LibraryItemId,
    occurrence_id: OccurrenceId,
    detached: bool,
    pub title: String,
    pub cues: Vec<Cue>,
    pub original: Option<String>,
    pub credits: Vec<String>,
    pub chords: Vec<String>,
}

impl Item {
    pub fn slide_label(&self, index: usize) -> Cow<'_, str> {
        let label = self.cues[index].label.as_str();
        // The lyric parser's stanza labels also identify sections during a reparse.
        if self.original.is_some() && (label == "Stanza" || label.starts_with("Stanza ")) {
            Cow::Owned((index + 1).to_string())
        } else {
            Cow::Borrowed(label)
        }
    }

    pub fn single(title: impl Into<String>, content: Content) -> Self {
        let title = title.into();
        let cue = Cue::new(title.clone(), content);
        Self::with_cues(title, vec![cue])
    }

    pub fn with_cues(title: impl Into<String>, cues: Vec<Cue>) -> Self {
        Self {
            library_id: LibraryItemId::new(unique_id()),
            occurrence_id: OccurrenceId::new(unique_id()),
            detached: false,
            title: title.into(),
            cues,
            original: None,
            credits: Vec::new(),
            chords: Vec::new(),
        }
    }

    pub fn new_occurrence(mut self) -> Self {
        self.occurrence_id = OccurrenceId::new(unique_id());
        self
    }

    pub fn replace_song(&mut self, mut edited: Self) {
        // The paste editor reparses the text. Reuse IDs by section occurrence when possible.
        let mut previous = HashMap::<_, VecDeque<_>>::new();
        for cue in &self.cues {
            previous
                .entry(cue.label.as_str())
                .or_default()
                .push_back(cue);
        }
        for cue in &mut edited.cues {
            if let Some(prior) = previous
                .get_mut(cue.label.as_str())
                .and_then(VecDeque::pop_front)
            {
                cue.id.clone_from(&prior.id);
                cue.canvas = prior.canvas;
                cue.backgrounds.clone_from(&prior.backgrounds);
            }
        }
        edited.library_id = self.library_id.clone();
        edited.occurrence_id = self.occurrence_id.clone();
        edited.detached = self.detached;
        *self = edited;
    }

    pub fn song(title: impl Into<String>, original: impl Into<String>) -> Self {
        let original = original.into();
        let mut lyrics = Lyrics::default();
        for line in original.lines() {
            lyrics.add_line(line.trim().trim_start_matches('\u{feff}'));
        }
        lyrics.finish_section();
        let Lyrics {
            cues,
            credits,
            chords,
            ..
        } = lyrics;
        let mut item = Self::with_cues(title, cues);
        item.original = Some(original);
        item.credits = credits;
        item.chords = chords;
        item
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cue {
    id: SlideId,
    pub label: String,
    pub content: Content,
    pub canvas: model::Canvas,
    pub backgrounds: Vec<SlideBackground>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlideBackground {
    Color([u8; 4]),
    Image {
        path: PathBuf,
        fit: ImageFit,
        opacity: u8,
    },
}

impl Cue {
    pub fn new(label: impl Into<String>, content: Content) -> Self {
        Self {
            id: SlideId::new(unique_id()),
            label: label.into(),
            content,
            canvas: seeds::DESIGN_CANVAS,
            backgrounds: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Content {
    Text {
        text: String,
        reference: Option<String>,
    },
    Image {
        path: PathBuf,
    },
    Video {
        path: PathBuf,
    },
    Countdown {
        seconds: u32,
    },
    Blank,
    Overlay {
        text: String,
        subtitle: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    Fullscreen,
    LowerThird,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Room {
    pub name: String,
    pub projector_monitor: Option<String>,
    pub projector_layout: Layout,
    pub obs_layout: Layout,
    pub obs_port: u16,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            name: "Main room".into(),
            projector_monitor: None,
            projector_layout: Layout::Fullscreen,
            obs_layout: Layout::LowerThird,
            obs_port: 17358,
        }
    }
}

#[derive(Default)]
pub struct Session {
    pub selected: Option<(usize, usize)>,
    pub preview: Option<Cue>,
    pub live: Option<Cue>,
    pub live_overlay: Option<Cue>,
    pub rehearsal: bool,
    pub revision: u64,
    pub overlay_revision: u64,
    pub obs_clear: bool,
    preview_order: Option<ServiceOrder>,
    live_order: Option<ServiceOrder>,
    live_from_order: bool,
    live_item_title: Option<String>,
}

#[derive(Clone)]
struct ServiceOrder {
    presentation_id: String,
    cues: Vec<PlannedCue>,
    position: usize,
}

#[derive(Clone)]
pub struct PlannedCue {
    pub item_title: String,
    pub slide_label: String,
    pub cue: Cue,
    occurrence_id: OccurrenceId,
}

impl Session {
    pub fn select(&mut self, presentation: &Presentation, item: usize, cue: usize) {
        let Some(selected) = presentation
            .items
            .get(item)
            .and_then(|item| item.cues.get(cue))
        else {
            self.clear_preview();
            return;
        };
        let position = presentation.items[..item]
            .iter()
            .map(|item| item.cues.len())
            .sum::<usize>()
            + cue;
        self.selected = Some((item, cue));
        self.preview = Some(selected.clone());
        self.preview_order = Some(ServiceOrder {
            presentation_id: presentation.id.clone(),
            cues: presentation
                .items
                .iter()
                .flat_map(|entry| {
                    entry
                        .cues
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(|(index, cue)| PlannedCue {
                            item_title: entry.title.clone(),
                            slide_label: entry.slide_label(index).into_owned(),
                            cue,
                            occurrence_id: entry.occurrence_id.clone(),
                        })
                })
                .collect(),
            position,
        });
    }

    pub fn clear_preview(&mut self) {
        self.selected = None;
        self.preview = None;
        self.preview_order = None;
    }

    pub fn quick_preview(&mut self, cue: Cue) {
        self.clear_preview();
        self.preview = Some(cue);
    }

    pub fn publish(&mut self) {
        if self.rehearsal {
            return;
        }
        if let Some(cue) = self.preview.clone() {
            if let Some(order) = &self.preview_order {
                self.live_order = Some(order.clone());
            }
            self.live_from_order = self.preview_order.is_some();
            let title = self
                .live_from_order
                .then(|| self.live_neighbor(0))
                .flatten()
                .map(|entry| entry.item_title.clone());
            self.publish_cue(cue, title);
        }
    }

    pub fn live_item_title(&self) -> Option<&str> {
        self.live_item_title.as_deref()
    }

    pub fn live_neighbor(&self, offset: isize) -> Option<&PlannedCue> {
        let order = self.live_order.as_ref()?;
        order.cues.get(order.position.checked_add_signed(offset)?)
    }

    pub fn live_position(&self) -> Option<(usize, usize)> {
        let order = self.live_order.as_ref()?;
        Some((order.position + 1, order.cues.len()))
    }

    pub fn live_selection(&self, presentation: &Presentation) -> Option<(usize, usize)> {
        let order = self.live_order.as_ref()?;
        let planned = order.cues.get(order.position)?;
        let active = if matches!(planned.cue.content, Content::Overlay { .. }) {
            self.live_overlay.as_ref()
        } else {
            self.live.as_ref()
        };
        if self.live_from_order
            && order.presentation_id == presentation.id
            && active == Some(&planned.cue)
        {
            let (index, item) = presentation
                .items
                .iter()
                .enumerate()
                .find(|(_, item)| item.occurrence_id == planned.occurrence_id)?;
            let cue = item.cues.iter().position(|cue| cue == &planned.cue)?;
            return Some((index, cue));
        }
        None
    }

    pub fn step_live(&mut self, offset: isize) -> bool {
        if self.rehearsal {
            return false;
        }
        let Some(order) = &mut self.live_order else {
            return false;
        };
        let Some(position) = order.position.checked_add_signed(offset) else {
            return false;
        };
        let Some(entry) = order.cues.get(position).cloned() else {
            return false;
        };
        order.position = position;
        self.live_from_order = true;
        self.publish_cue(entry.cue, Some(entry.item_title));
        true
    }

    fn publish_cue(&mut self, cue: Cue, item_title: Option<String>) {
        if matches!(cue.content, Content::Overlay { .. }) {
            self.live_overlay = Some(cue);
            self.overlay_revision = self.overlay_revision.wrapping_add(1);
        } else {
            self.live = Some(cue);
            self.live_item_title = item_title;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn blank(&mut self) {
        if !self.rehearsal {
            self.live = None;
            self.live_item_title = None;
            self.live_overlay = None;
            self.revision = self.revision.wrapping_add(1);
            self.overlay_revision = self.overlay_revision.wrapping_add(1);
        }
    }

    pub fn clear_overlay(&mut self) {
        if !self.rehearsal {
            self.live_overlay = None;
            self.overlay_revision = self.overlay_revision.wrapping_add(1);
        }
    }

    pub fn clear_obs(&mut self) {
        if !self.rehearsal {
            self.obs_clear = true;
        }
    }

    pub fn restore_obs(&mut self) {
        if !self.rehearsal {
            self.obs_clear = false;
        }
    }
}

fn unique_id() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{:x}-{:x}-{:x}",
        elapsed.as_nanos(),
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed),
    )
}

#[derive(Default)]
struct Lyrics<'a> {
    cues: Vec<Cue>,
    credits: Vec<String>,
    chords: Vec<String>,
    section: Option<(String, usize)>,
    lines: Vec<&'a str>,
    previous_sections: HashMap<String, Vec<&'a str>>,
    stanza: usize,
}

impl<'a> Lyrics<'a> {
    fn add_line(&mut self, line: &'a str) {
        if line.is_empty() {
            if !self.lines.is_empty() {
                self.finish_section();
            }
        } else if let Some(heading) = section_heading(line) {
            self.finish_section();
            self.section = Some(heading);
        } else if credit_line(line) {
            self.credits.push(line.to_owned());
        } else if chord_line(line) {
            self.chords.push(line.to_owned());
        } else if !matches!(
            line.to_ascii_lowercase().as_str(),
            "[lyrics]" | "[end lyrics]"
        ) {
            self.lines.push(line);
        }
    }

    fn finish_section(&mut self) {
        if self.section.is_none() && self.lines.is_empty() {
            return;
        }
        let (label, repeats) = self.section.take().unwrap_or_else(|| {
            self.stanza += 1;
            (format!("Stanza {}", self.stanza), 1)
        });
        let mut lines = std::mem::take(&mut self.lines);
        if lines.is_empty() {
            if let Some(previous) = self.previous_sections.get(&label) {
                lines.clone_from(previous);
            }
        } else {
            self.previous_sections.insert(label.clone(), lines.clone());
        }
        let pages = lines.chunks(4);
        for repeat in 1..=repeats {
            let occurrence = if repeats > 1 {
                format!("{label} ({repeat}/{repeats})")
            } else {
                label.clone()
            };
            for (index, page) in pages.clone().enumerate() {
                self.cues.push(Cue::new(
                    if pages.len() > 1 {
                        format!("{occurrence} · {}/{}", index + 1, pages.len())
                    } else {
                        occurrence.clone()
                    },
                    Content::Text {
                        text: page.join("\n"),
                        reference: None,
                    },
                ));
            }
        }
    }
}

fn section_heading(line: &str) -> Option<(String, usize)> {
    let line = line.trim_end_matches(':').trim_end();
    let line = unbracket(line).unwrap_or(line);
    let lower = line.to_ascii_lowercase();
    let mut heading = lower.trim();
    let mut repeats = 1;
    if let Some((before, count)) = heading.rsplit_once(' ') {
        let count = count.trim_matches(['(', ')']);
        if let Some(count) = count.strip_prefix('x').or_else(|| count.strip_prefix('×')) {
            repeats = count
                .parse()
                .ok()
                .filter(|count| (1..=20).contains(count))?;
            heading = unbracket(before.trim_end()).unwrap_or(before.trim_end());
        }
    }
    for (candidate, label) in [
        ("pre-chorus", "Pre-Chorus"),
        ("pre chorus", "Pre-Chorus"),
        ("prechorus", "Pre-Chorus"),
        ("instrumental", "Instrumental"),
        ("interlude", "Interlude"),
        ("refrain", "Refrain"),
        ("chorus", "Chorus"),
        ("bridge", "Bridge"),
        ("stanza", "Stanza"),
        ("verse", "Verse"),
        ("intro", "Intro"),
        ("outro", "Outro"),
        ("ending", "Ending"),
        ("vamp", "Vamp"),
        ("tag", "Tag"),
    ] {
        if let Some(suffix) = heading.strip_prefix(candidate) {
            if suffix.is_empty() {
                return Some((label.into(), repeats));
            }
            let suffix = suffix.strip_prefix(char::is_whitespace)?.trim();
            if !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit()) {
                return Some((format!("{label} {suffix}"), repeats));
            }
        }
    }
    None
}

fn unbracket(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']')
}

fn credit_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    line.starts_with('©')
        || [
            "ccli song #",
            "ccli license #",
            "copyright:",
            "author:",
            "artist:",
            "writer:",
            "composer:",
            "lyricist:",
            "arranger:",
            "publisher:",
            "written by:",
            "words by:",
            "music by:",
            "lyrics by:",
            "words and music by:",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

fn chord_line(line: &str) -> bool {
    let tokens: Vec<_> = line.split_whitespace().collect();
    let bracketed = tokens
        .iter()
        .all(|token| unbracket(token).is_some_and(chord_token));
    (tokens.len() >= 2 && bracketed)
        || (tokens.len() >= 3
            && tokens.iter().any(|token| token.len() > 1)
            && tokens.iter().all(|token| chord_token(token)))
}

fn chord_token(token: &str) -> bool {
    fn note(token: &str) -> Option<&str> {
        let rest = token.strip_prefix(['A', 'B', 'C', 'D', 'E', 'F', 'G'])?;
        Some(rest.strip_prefix(['b', '#']).unwrap_or(rest))
    }
    let (chord, bass) = token
        .split_once('/')
        .map_or((token, None), |(chord, bass)| (chord, Some(bass)));
    bass.is_none_or(|bass| note(bass) == Some(""))
        && note(chord).is_some_and(|suffix| {
            matches!(
                suffix,
                "" | "m"
                    | "7"
                    | "m7"
                    | "maj7"
                    | "sus2"
                    | "sus4"
                    | "sus"
                    | "add9"
                    | "dim"
                    | "aug"
                    | "5"
                    | "6"
                    | "9"
                    | "m9"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn text(label: &str) -> Content {
        Content::Text {
            text: label.into(),
            reference: None,
        }
    }

    #[test]
    fn paste_preserves_original_repeated_and_ambiguous_lyrics() {
        let paste = concat!(
            "[Verse 1]\r\n  Grace for today   \r\nChorus of our hearts\r\nA  A  A\r\n\r\n",
            "[Chorus] x2\r\nC G Am F\r\nWe'll sing again\r\n\r\n",
            "Chorus\r\nBridge\r\nCarry me home\r\nCCLI Song #123\r\nAuthor: Rehearsal team",
        );
        let song = Item::song("Grace", paste);
        assert_eq!(song.original.as_deref(), Some(paste));
        assert_eq!(song.credits, ["CCLI Song #123", "Author: Rehearsal team"]);
        assert_eq!(song.chords, ["C G Am F"]);
        assert_eq!(song.cues.len(), 5);
        assert_eq!(song.cues[0].label, "Verse 1");
        assert_eq!(
            song.cues[0].content,
            text("Grace for today\nChorus of our hearts\nA  A  A")
        );
        assert_eq!(song.cues[1].label, "Chorus (1/2)");
        assert_eq!(song.cues[2].label, "Chorus (2/2)");
        assert_eq!(song.cues[3].label, "Chorus");
        assert!(
            song.cues[1..=3]
                .iter()
                .all(|cue| cue.content == text("We'll sing again"))
        );
        assert_eq!(song.cues[4].content, text("Carry me home"));
    }

    #[test]
    fn preview_switch_rehearsal_and_obs_clear_leave_live_independent() {
        let mut service = Presentation::new("Sunday");
        service.items.push(Item::single("Welcome", text("Welcome")));
        service.items.push(Item::single("Prayer", text("Prayer")));
        let mut other = Presentation::new("Other service");
        other.items.push(Item::single("Song", text("Song")));
        let mut session = Session::default();

        session.select(&service, 0, 0);
        assert!(session.live.is_none());
        session.publish();
        assert_eq!(session.revision, 1);
        let welcome = session.live.clone();
        assert_eq!(session.live_item_title(), Some("Welcome"));
        assert_eq!(session.live_selection(&service), Some((0, 0)));
        assert_eq!(session.live_position(), Some((1, 2)));
        assert_eq!(session.live_neighbor(1).unwrap().item_title, "Prayer");
        service.items.swap(0, 1);
        assert_eq!(session.live_selection(&service), Some((1, 0)));
        service.items[1].cues[0].content = text("Edited");
        assert_eq!(session.live_selection(&service), None);
        assert_eq!(session.live, welcome);
        session.select(&other, 0, 0);
        assert_eq!(session.live, welcome);
        assert_eq!(session.live_item_title(), Some("Welcome"));
        assert_eq!(session.preview.as_ref().unwrap().label, "Song");
        assert_eq!(session.live_selection(&other), None);
        assert_eq!(session.live_neighbor(1).unwrap().cue.label, "Prayer");

        session.rehearsal = true;
        session.publish();
        session.blank();
        session.clear_obs();
        assert!(!session.step_live(1));
        assert_eq!(session.live, welcome);
        assert!(!session.obs_clear);
        assert_eq!(session.revision, 1);

        session.rehearsal = false;
        service.items.clear();
        session.clear_obs();
        assert!(session.step_live(1));
        assert!(session.obs_clear);
        assert_eq!(session.live.as_ref().unwrap().label, "Prayer");
        assert_eq!(session.live_position(), Some((2, 2)));
        assert_eq!(session.live_selection(&service), None);
        assert!(session.live_neighbor(1).is_none());
        assert_eq!(session.preview.as_ref().unwrap().label, "Song");
        session.restore_obs();
        assert!(!session.obs_clear);
        assert!(session.step_live(-1));
        assert_eq!(session.live, welcome);
    }

    #[test]
    fn quick_scripture_and_overlay_keep_the_planned_position_and_base() {
        let mut service = Presentation::new("Sunday");
        service.items.push(Item::single("Welcome", text("Welcome")));
        service.items.push(Item::single("Prayer", text("Prayer")));
        let mut session = Session::default();
        session.select(&service, 0, 0);
        session.publish();

        session.quick_preview(Cue::new("Quick Scripture", text("John 3:16")));
        session.publish();
        assert_eq!(session.live.as_ref().unwrap().label, "Quick Scripture");
        assert_eq!(session.live_item_title(), None);
        assert_eq!(session.live_selection(&service), None);
        assert_eq!(session.live_neighbor(1).unwrap().cue.label, "Prayer");
        assert!(session.step_live(1));
        assert_eq!(session.live.as_ref().unwrap().label, "Prayer");
        assert_eq!(session.live_item_title(), Some("Prayer"));

        let revision = session.revision;
        session.quick_preview(Cue::new(
            "Speaker",
            Content::Overlay {
                text: "Jo".into(),
                subtitle: "Speaker".into(),
            },
        ));
        session.publish();
        assert_eq!(session.live_overlay.as_ref().unwrap().label, "Speaker");
        assert_eq!(session.live.as_ref().unwrap().label, "Prayer");
        assert_eq!(session.live_item_title(), Some("Prayer"));
        assert_eq!(session.revision, revision);
        session.clear_overlay();
        assert!(session.live_overlay.is_none());
        assert_eq!(session.revision, revision);
    }

    #[test]
    fn presentation_and_room_reopen_separately_and_recover_last_good_save() {
        let root = std::env::temp_dir().join(format!("showsure-core-test-{}", unique_id()));
        let store = Store::new(root.clone());
        let mut service = Presentation::new("Sunday");
        service
            .items
            .push(Item::song("Grace", "[Verse 1]\nAmazing grace"));
        store.save(&mut service).unwrap();
        let mut duplicate = service.duplicate("Next Sunday");
        assert_ne!(duplicate.id, service.id);
        assert_ne!(
            duplicate.items[0].occurrence_id,
            service.items[0].occurrence_id
        );
        assert_eq!(duplicate.items[0].library_id, service.items[0].library_id);
        assert_eq!(duplicate.items[0].cues, service.items[0].cues);
        store.save(&mut duplicate).unwrap();
        duplicate.title = "Saturday rehearsal".into();
        store.save(&mut duplicate).unwrap();
        let room = Room {
            name: "Sanctuary".into(),
            projector_monitor: Some("Display 2".into()),
            ..Room::default()
        };
        store.save_room(&room).unwrap();

        let reopened = Store::new(root.clone());
        assert_eq!(reopened.open(&service.id).unwrap(), service);
        assert_eq!(reopened.open(&duplicate.id).unwrap(), duplicate);
        assert_eq!(reopened.recent().unwrap().len(), 2);
        assert_eq!(reopened.load_room().unwrap(), room);
        fs::write(reopened.root().join("state.json"), b"{invalid json").unwrap();
        assert_eq!(
            reopened.open(&duplicate.id).unwrap().title,
            "Saturday rehearsal"
        );
        assert_eq!(reopened.load_room().unwrap(), Room::default());
        assert!(reopened.open("../room").is_err());
        assert!(Session::default().live.is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
