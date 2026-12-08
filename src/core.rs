use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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
            items: self.items.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Item {
    pub title: String,
    pub cues: Vec<Cue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<String>,
}

impl Item {
    pub fn single(title: impl Into<String>, content: Content) -> Self {
        let title = title.into();
        Self {
            cues: vec![Cue {
                label: title.clone(),
                content,
            }],
            title,
            original: None,
            credits: Vec::new(),
            chords: Vec::new(),
        }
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
        Self {
            title: title.into(),
            original: Some(original),
            cues,
            credits,
            chords,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Cue {
    pub label: String,
    pub content: Content,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Layout {
    Fullscreen,
    LowerThird,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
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
    pub cue: Cue,
    item: usize,
    index: usize,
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
                .enumerate()
                .flat_map(|(item, entry)| {
                    entry
                        .cues
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(move |(index, cue)| PlannedCue {
                            item_title: entry.title.clone(),
                            cue,
                            item,
                            index,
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
        if self.live_from_order && order.presentation_id == presentation.id && active.is_some() {
            let item = presentation.items.get(planned.item)?;
            if item.title == planned.item_title
                && item.cues.get(planned.index) == Some(&planned.cue)
            {
                return Some((planned.item, planned.index));
            }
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

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn local() -> io::Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|path| !path.is_empty())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA is unavailable")
            })?;
        Ok(Self::new(PathBuf::from(base).join("ShowSure")))
    }

    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn presentations(&self) -> PathBuf {
        self.root.join("presentations")
    }

    fn presentation_path(&self, id: &str) -> io::Result<PathBuf> {
        if id.is_empty()
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid presentation ID",
            ));
        }
        Ok(self.presentations().join(format!("{id}.json")))
    }

    pub fn save(&self, presentation: &Presentation) -> io::Result<()> {
        save_json(&self.presentation_path(&presentation.id)?, presentation)
    }

    pub fn open(&self, id: &str) -> io::Result<Presentation> {
        let presentation: Presentation = load_json(&self.presentation_path(id)?)?;
        if presentation.id != id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Presentation ID does not match its file",
            ));
        }
        Ok(presentation)
    }

    pub fn recent(&self) -> io::Result<Vec<Presentation>> {
        let entries = match fs::read_dir(self.presentations()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut modified_by_id = HashMap::new();
        for entry in entries {
            let entry = entry?;
            let Some(name) = entry.file_name().into_string().ok() else {
                continue;
            };
            let Some(id) = name
                .strip_suffix(".json")
                .or_else(|| name.strip_suffix(".json.bak"))
            else {
                continue;
            };
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(UNIX_EPOCH);
            modified_by_id
                .entry(id.to_owned())
                .and_modify(|previous: &mut SystemTime| *previous = (*previous).max(modified))
                .or_insert(modified);
        }
        let mut modified_by_id: Vec<_> = modified_by_id.into_iter().collect();
        modified_by_id
            .sort_unstable_by(|(id_a, a), (id_b, b)| b.cmp(a).then_with(|| id_b.cmp(id_a)));
        Ok(modified_by_id
            .into_iter()
            .filter_map(|(id, _)| self.open(&id).ok())
            .collect())
    }

    pub fn load_room(&self) -> io::Result<Room> {
        match load_json(&self.root.join("room.json")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Room::default()),
            result => result,
        }
    }

    pub fn save_room(&self, room: &Room) -> io::Result<()> {
        save_json(&self.root.join("room.json"), room)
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

fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let read = |file: &Path| -> io::Result<T> {
        let bytes = fs::read(file)?;
        serde_json::from_slice(&bytes).map_err(io::Error::other)
    };
    match read(path) {
        Ok(value) => Ok(value),
        Err(error) => read(&path.with_extension("json.bak")).map_err(|_| error),
    }
}

fn save_json<T: Serialize + serde::de::DeserializeOwned>(path: &Path, value: &T) -> io::Result<()> {
    let directory = path.parent().expect("store files have a parent directory");
    fs::create_dir_all(directory)?;
    let data = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    match fs::read(path) {
        Ok(old) if serde_json::from_slice::<T>(&old).is_ok() => {
            write_atomic(&path.with_extension("json.bak"), &old)?;
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    write_atomic(path, &data)
}

fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", unique_id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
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
                self.cues.push(Cue {
                    label: if pages.len() > 1 {
                        format!("{occurrence} · {}/{}", index + 1, pages.len())
                    } else {
                        occurrence.clone()
                    },
                    content: Content::Text {
                        text: page.join("\n"),
                        reference: None,
                    },
                });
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

        session.quick_preview(Cue {
            label: "Quick Scripture".into(),
            content: text("John 3:16"),
        });
        session.publish();
        assert_eq!(session.live.as_ref().unwrap().label, "Quick Scripture");
        assert_eq!(session.live_item_title(), None);
        assert_eq!(session.live_selection(&service), None);
        assert_eq!(session.live_neighbor(1).unwrap().cue.label, "Prayer");
        assert!(session.step_live(1));
        assert_eq!(session.live.as_ref().unwrap().label, "Prayer");
        assert_eq!(session.live_item_title(), Some("Prayer"));

        let revision = session.revision;
        session.quick_preview(Cue {
            label: "Speaker".into(),
            content: Content::Overlay {
                text: "Jo".into(),
                subtitle: "Speaker".into(),
            },
        });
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
        store.save(&service).unwrap();
        let mut duplicate = service.duplicate("Next Sunday");
        assert_ne!(duplicate.id, service.id);
        assert_eq!(duplicate.items, service.items);
        store.save(&duplicate).unwrap();
        duplicate.title = "Saturday rehearsal".into();
        store.save(&duplicate).unwrap();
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
        let damaged = reopened.presentation_path(&duplicate.id).unwrap();
        fs::write(damaged, b"{invalid json").unwrap();
        assert_eq!(reopened.open(&duplicate.id).unwrap().title, "Next Sunday");
        assert!(reopened.open("../room").is_err());
        assert!(Session::default().live.is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
