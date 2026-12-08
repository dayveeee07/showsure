use eframe::egui::{
    self, Button, Context, DragValue, Id, Key, Modal, RichText, ScrollArea, TextEdit, Ui,
};

use crate::core::{Content, Item, Presentation};
use crate::hymnal::{self, Catalog};
use crate::scripture;

use super::theme::{ATTENTION, DIVIDER, PANEL, card, primary, secondary};
use super::{Operator, cue_excerpt};

pub(super) enum Dialog {
    Presentation(NewPresentation),
    Song(SongEditor),
    Scripture(ScriptureEditor),
    Item(NewItem),
    Remove(usize),
    CueText(CueTextEditor),
}

impl Dialog {
    pub(super) fn scripture() -> Self {
        Self::Scripture(ScriptureEditor {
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SongMode {
    #[default]
    Paste,
    Search,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SongSource {
    #[default]
    Saved,
    Online,
}

pub(super) struct SongEditor {
    title: String,
    original: String,
    parsed: Item,
    mode: SongMode,
    source: SongSource,
    query: String,
    edit_index: Option<usize>,
    focus: bool,
}

impl Default for SongEditor {
    fn default() -> Self {
        Self {
            title: String::new(),
            original: String::new(),
            parsed: Item::song("", ""),
            mode: SongMode::Paste,
            source: SongSource::Saved,
            query: String::new(),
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
            mode: SongMode::Paste,
            source: SongSource::Saved,
            query: String::new(),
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
            Dialog::Song(_) => ("song-editor", 568.0),
            Dialog::Scripture(_) => ("scripture-editor", 515.0),
            Dialog::Item(_) => ("item-editor", 425.0),
            Dialog::Remove(_) => ("remove-item", 365.0),
            Dialog::CueText(_) => ("cue-text", 425.0),
        };
        let response = Modal::new(Id::new(id))
            .frame(card(PANEL, DIVIDER, 16).corner_radius(12))
            .show(ctx, |ui| {
                ui.set_width(width.min((ctx.content_rect().width() - 62.0).max(220.0)));
                match &mut dialog {
                    Dialog::Presentation(draft) => self.presentation_dialog(ui, draft),
                    Dialog::Song(draft) => self.song_dialog(ui, draft),
                    Dialog::Scripture(draft) => self.scripture_dialog(ui, draft),
                    Dialog::Item(draft) => self.item_dialog(ui, draft),
                    Dialog::Remove(index) => self.remove_dialog(ui, *index),
                    Dialog::CueText(draft) => self.cue_text_dialog(ui, draft),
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
            if self.save_presentation()
                && let Some(playlist) = &self.presentation
            {
                self.remember_playlist(&playlist.id.clone());
            }
            return true;
        }
        cancel
    }

    fn song_dialog(&mut self, ui: &mut Ui, draft: &mut SongEditor) -> bool {
        let editing = draft.edit_index.is_some();
        ui.heading(if editing { "Edit lyrics" } else { "Add Song" });
        if editing {
            secondary(ui, "Edits apply to this playlist item.");
        } else {
            let previous = draft.mode;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut draft.mode, SongMode::Paste, "Paste lyrics");
                let _search =
                    ui.selectable_value(&mut draft.mode, SongMode::Search, "Search songs");
                #[cfg(test)]
                super::desktop_tests::record_target(&_search, "search-songs");
            });
            ui.separator();
            draft.focus |= previous != draft.mode;
            if draft.mode == SongMode::Search {
                return self.song_search(ui, draft);
            }
        }

        ui.label("Song title");
        let changed = ui
            .add(
                TextEdit::singleline(&mut draft.title)
                    .desired_width(f32::INFINITY)
                    .hint_text("Optional"),
            )
            .changed();
        ui.label("Use a blank line between sections. Headings like [Verse 1] and [Chorus] are recognized.");
        let height = (ui.ctx().content_rect().height() * 0.43).clamp(100.0, 290.0);
        let response = ScrollArea::vertical()
            .id_salt("raw-lyrics")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut draft.original)
                        .hint_text("Paste or type lyrics")
                        .desired_width(f32::INFINITY)
                        .desired_rows(10),
                )
            })
            .inner;
        focus_first(&response, &mut draft.focus);
        if changed || response.changed() {
            draft.refresh();
        }
        let count = draft.parsed.cues.len();
        if count > 0 {
            secondary(
                ui,
                if count == 1 {
                    "1 slide".to_owned()
                } else {
                    format!("{count} slides")
                },
            );
        }
        let button = if editing {
            "Save song"
        } else {
            "Add to playlist"
        };
        let (commit, cancel) = dialog_actions(ui, button, count > 0);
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

    fn song_search(&mut self, ui: &mut Ui, draft: &mut SongEditor) -> bool {
        let previous = draft.source;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut draft.source, SongSource::Saved, "Saved songs");
            let _online =
                ui.selectable_value(&mut draft.source, SongSource::Online, "Online hymns");
            #[cfg(test)]
            super::desktop_tests::record_target(&_online, "online-hymns");
        });
        draft.focus |= previous != draft.source;
        let field = ui.add(
            TextEdit::singleline(&mut draft.query)
                .hint_text("Search by title or author")
                .desired_width(f32::INFINITY),
        );
        focus_first(&field, &mut draft.focus);
        let query = draft.query.trim().to_lowercase();
        let max_height = (ui.ctx().content_rect().height() * 0.48).clamp(110.0, 322.0);
        if draft.source == SongSource::Online {
            self.hymn_catalog.poll();
            ui.hyperlink_to(
                "Open Hymnal Project · public-domain catalog",
                hymnal::SOURCE,
            );
            match &self.hymn_catalog {
                Catalog::Idle => self.hymn_catalog.load(),
                Catalog::Loading(_) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        secondary(ui, "Loading hymn catalog…");
                    });
                }
                Catalog::Failed(error) => {
                    ui.label(RichText::new(error).color(ATTENTION));
                    if ui.button("Retry").clicked() {
                        self.hymn_catalog.load();
                    }
                }
                Catalog::Ready(_) => {}
            }
            if matches!(self.hymn_catalog, Catalog::Loading(_)) {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let item = ScrollArea::vertical()
            .id_salt(("song-search", draft.source == SongSource::Online))
            .max_height(max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| match draft.source {
                SongSource::Saved => {
                    let matches = self.library.iter().filter(|item| {
                        item.original.is_some()
                            && (item.title.to_lowercase().contains(&query)
                                || item
                                    .credits
                                    .iter()
                                    .any(|line| line.to_lowercase().contains(&query)))
                    });
                    song_results(
                        ui,
                        matches.map(|item| (item.title.as_str(), "", item)),
                        "No matching saved songs.",
                    )
                    .cloned()
                }
                SongSource::Online => match &self.hymn_catalog {
                    Catalog::Ready(hymns) if query.is_empty() => {
                        secondary(
                            ui,
                            format!("Search {} hymns by title or author.", hymns.len()),
                        );
                        None
                    }
                    Catalog::Ready(hymns) => song_results(
                        ui,
                        hymns
                            .iter()
                            .filter(|hymn| hymn.matches(&query))
                            .map(|hymn| (hymn.title.as_str(), hymn.credits.as_str(), hymn)),
                        "No matching hymns.",
                    )
                    .map(hymnal::Hymn::to_item),
                    _ => None,
                },
            })
            .inner;
        if let Some(item) = item {
            self.add_item(item);
            return true;
        }
        ui.button("Cancel").clicked()
    }

    fn scripture_dialog(&mut self, ui: &mut Ui, draft: &mut ScriptureEditor) -> bool {
        ui.heading("Add Scripture");
        secondary(ui, "World English Bible, Protestant Edition · offline");
        draft.search(ui);
        match &draft.result {
            Some(Ok(item)) => {
                ScrollArea::vertical()
                    .id_salt("scripture-results")
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for cue in &item.cues {
                            ui.label(RichText::new(&cue.label).strong());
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
        let (commit, cancel) = dialog_actions(ui, "Add Scripture", valid);
        if commit && let Some(Ok(item)) = draft.result.take() {
            self.add_item(item);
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
}

fn song_results<T>(
    ui: &mut Ui,
    results: impl Iterator<Item = (impl AsRef<str>, impl AsRef<str>, T)>,
    empty: &str,
) -> Option<T> {
    let mut found = false;
    for (title, detail, result) in results {
        let _first = !found;
        found = true;
        let title = title.as_ref();
        let detail = detail.as_ref();
        if ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let add = ui
                    .button("Add")
                    .on_hover_text(format!("Add {title} to playlist"));
                #[cfg(test)]
                if _first {
                    super::desktop_tests::record_target(&add, "add-song-result");
                }
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(title).truncate())
                        .on_hover_text(title);
                    if !detail.is_empty() {
                        ui.add(egui::Label::new(RichText::new(detail).small()).truncate())
                            .on_hover_text(detail);
                    }
                });
                add.clicked()
            })
            .inner
        {
            return Some(result);
        }
        ui.separator();
    }
    if !found {
        secondary(ui, empty);
    }
    None
}

fn dialog_actions(ui: &mut Ui, action: &str, enabled: bool) -> (bool, bool) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let commit = primary(ui, action, enabled);
        #[cfg(test)]
        if action == "Add to playlist" {
            super::desktop_tests::record_target(&commit, "paste-song");
        }
        let cancel = ui.button("Cancel").clicked();
        (commit.clicked(), cancel)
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

pub(super) struct CueTextEditor {
    item: usize,
    cue: usize,
    text: String,
    subtitle: Option<String>,
    focus: bool,
}

impl CueTextEditor {
    pub(super) fn new(item: usize, cue: usize, text: String, subtitle: Option<String>) -> Self {
        Self {
            item,
            cue,
            text,
            subtitle,
            focus: true,
        }
    }
}

impl ScriptureEditor {
    fn search(&mut self, ui: &mut Ui) {
        let (search, enter) = ui
            .horizontal(|ui| {
                let field = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text("Book, chapter and verse · e.g. John 3:16")
                        .desired_width((ui.available_width() - 88.0).max(90.0)),
                );
                let enter = enter_pressed(ui, &field);
                if field.changed() {
                    self.result = None;
                }
                focus_first(&field, &mut self.focus);
                let search = ui
                    .add_enabled(!self.query.trim().is_empty(), Button::new("Look up"))
                    .clicked();
                (search, enter)
            })
            .inner;
        if (search || enter) && !self.query.trim().is_empty() {
            self.result = Some(scripture::lookup(&self.query));
        }
    }
}

impl Operator {
    pub(super) fn open_scripture_drawer(&mut self) {
        self.switch_workspace(super::Workspace::Show);
        self.library_open = false;
        self.drawer
            .get_or_insert_with(ScriptureEditor::default)
            .focus = true;
    }

    pub(super) fn scripture_drawer(&mut self, ui: &mut Ui) {
        let Some(draft) = &mut self.drawer else {
            return;
        };
        draft.search(ui);
        let mut staged = None;
        ScrollArea::vertical()
            .id_salt("quick-scripture-results")
            .max_height(88.0)
            .show(ui, |ui| match &draft.result {
                Some(Ok(item)) => {
                    for (index, cue) in item.cues.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.button(format!("Preview {}", cue.label)).clicked() {
                                staged = Some((item.clone(), index));
                            }
                            ui.add(egui::Label::new(cue_excerpt(cue)).truncate())
                                .on_hover_text(cue_excerpt(cue));
                        });
                    }
                }
                Some(Err(error)) => {
                    ui.label(RichText::new(error).color(ATTENTION));
                }
                None => {
                    secondary(ui, "World English Bible, Protestant Edition · offline");
                }
            });
        if let Some((item, index)) = staged {
            self.stage_quick(item, index);
        }
    }

    fn cue_text_dialog(&mut self, ui: &mut Ui, draft: &mut CueTextEditor) -> bool {
        ui.heading("Edit slide text");
        secondary(ui, "Applies to this playlist item.");
        let response = ui.add(
            TextEdit::multiline(&mut draft.text)
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        focus_first(&response, &mut draft.focus);
        if let Some(subtitle) = &mut draft.subtitle {
            ui.label("Subtitle");
            ui.add(TextEdit::singleline(subtitle).desired_width(f32::INFINITY));
        }
        let (save, cancel) = dialog_actions(ui, "Save text", !draft.text.trim().is_empty());
        if save
            && let Some(cue) = self
                .presentation
                .as_mut()
                .and_then(|playlist| playlist.items.get_mut(draft.item))
                .and_then(|item| item.cues.get_mut(draft.cue))
        {
            let text = draft.text.trim().to_owned();
            cue.content = match &draft.subtitle {
                Some(subtitle) => Content::Overlay {
                    text,
                    subtitle: subtitle.trim().to_owned(),
                },
                None => Content::Text {
                    text,
                    reference: None,
                },
            };
            self.select(draft.item, draft.cue);
            self.dirty_presentation = true;
            self.save_presentation();
            return true;
        }
        cancel
    }
}
