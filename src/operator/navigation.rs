use eframe::egui::{
    self, Align, Button, ComboBox, Context, Label, Layout, RichText, ScrollArea, TextEdit, Ui,
};

use super::Operator;
use super::dialogs::{Dialog, ItemEditor, NewPresentation, SongEditor};
use super::theme::{
    self, ACCENT, ACTIVE, ATTENTION, DIVIDER, Icon, MUTED, PANEL, glyph, icon_button, panel,
    secondary,
};
use super::workspace::{item_icon, item_kind, service_row};
use crate::core::{Content, Item, Session};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Workspace {
    Show,
    Edit,
    Setup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LibraryFilter {
    All,
    Songs,
    Scripture,
    Media,
    Slides,
}

impl LibraryFilter {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Songs,
        Self::Scripture,
        Self::Media,
        Self::Slides,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All content",
            Self::Songs => "Songs",
            Self::Scripture => "Scripture",
            Self::Media => "Media",
            Self::Slides => "Slides & timers",
        }
    }

    fn matches(self, item: &Item) -> bool {
        let kind = item_kind(item);
        match self {
            Self::All => true,
            Self::Songs => kind == "Song",
            Self::Scripture => kind == "Scripture",
            Self::Media => matches!(kind, "Image" | "Video"),
            Self::Slides => !matches!(kind, "Song" | "Scripture" | "Image" | "Video"),
        }
    }
}

impl Operator {
    pub(super) fn navigation(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("navigation")
            .frame(panel(PANEL, 8).stroke(egui::Stroke::new(1.0_f32, DIVIDER)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new("ShowSure").font(theme::semibold(19.0)));
                    ui.add_space(8.0);
                    ui.separator();
                    for (workspace, icon, name) in [
                        (Workspace::Show, Icon::Slide, "Show"),
                        (Workspace::Edit, Icon::Edit, "Edit"),
                        (Workspace::Setup, Icon::Setup, "Setup"),
                    ] {
                        let selected = workspace == self.workspace
                            && !(workspace == Workspace::Show && self.library_open);
                        if icon_button(ui, icon, name, selected, true).clicked() {
                            self.switch_workspace(workspace);
                            if workspace == Workspace::Show {
                                self.library_open = false;
                            }
                        }
                    }
                    ui.separator();
                    let library_visible = self.workspace == Workspace::Show && self.library_open;
                    let library = icon_button(ui, Icon::Library, "Library", library_visible, true);
                    #[cfg(test)]
                    super::desktop_tests::record_target(&library, "library");
                    if library.clicked() {
                        self.switch_workspace(Workspace::Show);
                        self.library_open = !library_visible;
                        self.library_focus = self.library_open;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (label, color) = session_indicator(&self.session);
                        let label = if label == "Live" {
                            self.session
                                .live_item_title()
                                .or_else(|| {
                                    self.session
                                        .live
                                        .as_ref()
                                        .or(self.session.live_overlay.as_ref())
                                        .map(|cue| cue.label.as_str())
                                })
                                .map_or_else(
                                    || label.to_owned(),
                                    |title| format!("{label} · {title}"),
                                )
                        } else {
                            label.to_owned()
                        };
                        ui.add(
                            Label::new(RichText::new(label).font(theme::medium(12.0)).color(color))
                                .truncate(),
                        );
                    });
                });
            });
    }

    pub(super) fn switch_workspace(&mut self, next: Workspace) {
        if self.workspace != Workspace::Setup && next == Workspace::Setup {
            self.monitors = crate::outputs::monitors();
        }
        self.workspace = next;
    }

    pub(super) fn save_status(&mut self, ctx: &Context) {
        if !self.dirty_presentation && self.error.is_none() {
            return;
        }
        egui::TopBottomPanel::bottom("save-status")
            .frame(panel(PANEL, 8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(error) = &self.error {
                        ui.label(RichText::new(error).color(ATTENTION));
                    }
                    if self.dirty_presentation && ui.button("Retry playlist autosave").clicked() {
                        self.save_presentation();
                    }
                });
            });
    }

    pub(super) fn playlist_rail(&mut self, ctx: &Context) {
        let width = (ctx.content_rect().width() * 0.18).clamp(168.0, 248.0);
        egui::SidePanel::left("playlist-rail")
            .resizable(false)
            .exact_width(width)
            .frame(panel(PANEL, 12))
            .show(ctx, |ui| {
                ui.label(RichText::new("Playlist").font(theme::semibold(15.0)));
                ui.separator();
                self.playlist_panel(ui);
            });
    }

    fn playlist_panel(&mut self, ui: &mut Ui) {
        let mut open = None;
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Playlists…", |ui| {
                if ui.button("New Presentation").clicked() {
                    self.dialog = Some(Dialog::Presentation(NewPresentation::empty()));
                    ui.close();
                }
                if let Some(current) = &self.presentation
                    && ui.button("Duplicate Presentation").clicked()
                {
                    self.dialog = Some(Dialog::Presentation(NewPresentation::duplicate(current)));
                    ui.close();
                }
                if !self.recent.is_empty() {
                    ui.separator();
                    secondary(ui, "Open saved playlist");
                    ScrollArea::vertical().max_height(270.0).show(ui, |ui| {
                        for saved in &self.recent {
                            if ui.button(&saved.title).clicked() {
                                open = Some(saved.id.clone());
                                ui.close();
                            }
                        }
                    });
                }
            });
            if self.presentation.is_some() {
                self.add_content_menu(ui);
            }
        });
        if let Some(id) = open {
            self.open_recent(&id);
        }
        let has_playlist = self.presentation.is_some();
        if !has_playlist {
            secondary(ui, "Create or open a playlist to prepare your show.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding.x = 5.0;
            self.add_song_button(ui, true);
            self.add_scripture_button(ui, true);
        });
        ui.separator();

        let Some(presentation) = self.presentation.as_ref() else {
            return;
        };
        let count = presentation.items.len();
        let selected = self.session.selected.map(|(index, _)| index);
        let live = self
            .session
            .live_selection(presentation)
            .map(|(index, _)| index);
        if count == 0 {
            secondary(ui, "Add an item to the playlist.");
        }
        let mut chosen = None;
        let mut duplicate = None;
        let selection_key = ui.id().with("playlist-reveal");
        let reveal = ui.data_mut(|data| {
            let previous = data.get_temp::<usize>(selection_key);
            if let Some(index) = selected {
                data.insert_temp(selection_key, index);
            }
            previous != selected
        });
        ScrollArea::vertical()
            .id_salt("playlist-items")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (index, item) in presentation.items.iter().enumerate() {
                    let row = service_row(
                        ui,
                        index,
                        item,
                        selected == Some(index),
                        live == Some(index),
                    );
                    if row.clicked() {
                        chosen = Some(index);
                    }
                    if reveal && selected == Some(index) {
                        row.scroll_to_me(None);
                    }
                    row.context_menu(|ui| {
                        for (text, offset, valid) in [
                            ("Move up", -1, index > 0),
                            ("Move down", 1, index + 1 < count),
                        ] {
                            if ui.add_enabled(valid, Button::new(text)).clicked() {
                                chosen = Some(index);
                                duplicate = Some(PlaylistAction::Move(index, offset));
                                ui.close();
                            }
                        }
                        if ui.button("Duplicate occurrence").clicked() {
                            duplicate = Some(PlaylistAction::Duplicate(index));
                            ui.close();
                        }
                        if ui.button("Remove from playlist").clicked() {
                            self.dialog = Some(Dialog::Remove(index));
                            ui.close();
                        }
                    });
                }
            });
        if let Some(index) = chosen {
            self.library_open = false;
            self.select(index, 0);
        }
        match duplicate {
            Some(PlaylistAction::Move(index, offset)) => self.move_item(index, offset),
            Some(PlaylistAction::Duplicate(index)) => self.duplicate_occurrence(index),
            None => {}
        }
    }

    fn duplicate_occurrence(&mut self, index: usize) {
        if let Some(playlist) = &mut self.presentation
            && let Some(item) = playlist.items.get(index)
        {
            playlist
                .items
                .insert(index + 1, item.clone().new_occurrence());
            self.select(index + 1, 0);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    pub(super) fn library_workspace(&mut self, ui: &mut Ui) {
        ui.heading("Library");
        let ready = self.presentation.is_some();
        ui.horizontal_wrapped(|ui| {
            let search = ui.add(
                TextEdit::singleline(&mut self.library_search)
                    .hint_text("Search library")
                    .desired_width(ui.available_width().min(288.0)),
            );
            if std::mem::take(&mut self.library_focus) {
                search.request_focus();
            }
            ComboBox::from_id_salt("library-filter")
                .selected_text(self.library_filter.label())
                .width(116.0)
                .show_ui(ui, |ui| {
                    for filter in LibraryFilter::ALL {
                        ui.selectable_value(&mut self.library_filter, filter, filter.label());
                    }
                });
            ui.add_enabled_ui(ready, |ui| match self.library_filter {
                LibraryFilter::Songs => self.add_song_button(ui, true),
                LibraryFilter::Scripture => self.add_scripture_button(ui, true),
                LibraryFilter::Media => {
                    if ui.button("Add Media").clicked() {
                        self.add_media();
                    }
                }
                LibraryFilter::All | LibraryFilter::Slides => self.add_content_menu(ui),
            });
        });
        if !ready {
            secondary(ui, "Open a playlist to add library items.");
        }
        ui.separator();
        let query = self.library_search.trim().to_lowercase();
        let mut insert = None;
        ScrollArea::vertical()
            .id_salt("library-results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut matched = false;
                for item in self.library.iter().filter(|item| {
                    self.library_filter.matches(item) && item.title.to_lowercase().contains(&query)
                }) {
                    matched = true;
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(ready, Button::new("Add to playlist"))
                                .on_hover_text(format!("Add {} to playlist", item.title))
                                .clicked()
                            {
                                insert = Some(item.clone());
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                glyph(ui, item_icon(item), 20.0, ACCENT);
                                ui.add(
                                    Label::new(
                                        RichText::new(&item.title).font(theme::medium(13.0)),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(format!(
                                    "{} · {}",
                                    item.title,
                                    item_kind(item)
                                ));
                            });
                        });
                    });
                    ui.separator();
                }
                if !matched {
                    secondary(
                        ui,
                        if self.library.is_empty() {
                            "Your library is empty."
                        } else {
                            "No matching items."
                        },
                    );
                }
            });
        if let Some(item) = insert {
            self.add_item(item);
        }
    }

    fn add_song_button(&mut self, ui: &mut Ui, enabled: bool) {
        let add = icon_button(ui, Icon::Add, "Song", false, enabled).on_hover_text("Add a song");
        #[cfg(test)]
        super::desktop_tests::record_target(&add, "add-song");
        if add.clicked() {
            self.dialog = Some(Dialog::Song(SongEditor::default()));
        }
    }

    fn add_scripture_button(&mut self, ui: &mut Ui, enabled: bool) {
        if icon_button(ui, Icon::Scripture, "Scripture", false, enabled)
            .on_hover_text("Add Scripture to playlist")
            .clicked()
        {
            self.dialog = Some(Dialog::scripture());
        }
    }

    fn add_content_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Add…", |ui| {
            if ui.button("Media file").clicked() {
                self.add_media();
                ui.close();
            }
            for (label, editor) in [
                ("Text slide", ItemEditor::Text),
                ("Countdown", ItemEditor::Countdown),
                ("Announcement", ItemEditor::Announcement),
                ("Speaker name", ItemEditor::Speaker),
            ] {
                if ui.button(label).clicked() {
                    self.dialog = Some(Dialog::item(editor));
                    ui.close();
                }
            }
            if ui.button("Blank slide").clicked() {
                self.add_item(Item::single("Blank", Content::Blank));
                ui.close();
            }
        });
    }
}

enum PlaylistAction {
    Move(usize, isize),
    Duplicate(usize),
}

fn session_indicator(session: &Session) -> (&'static str, egui::Color32) {
    if session.rehearsal {
        ("Rehearsal · Preview only", ATTENTION)
    } else if session.live.is_some() || session.live_overlay.is_some() {
        ("Live", ACTIVE)
    } else if session.preview.is_some() {
        ("Preview ready", ACCENT)
    } else {
        ("Idle", MUTED)
    }
}
