mod dialogs;
mod theme;
mod workspace;

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontId, Key, Label, Layout as UiLayout, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, TextStyle, Ui, Vec2,
};

use crate::core::{Content, Cue, Item, Layout, Presentation, Room, Session, Store};
use crate::outputs::{self, Monitor, Outputs};

use self::dialogs::{Dialog, ItemEditor, NewPresentation, SongEditor};
use self::theme::{
    ACCENT, ATTENTION, BACKGROUND, DIVIDER, INSET, MUTED, PANEL, RAIL, TEXT, card, panel, primary,
    secondary,
};

pub struct Operator {
    store: Option<Store>,
    presentation: Option<Presentation>,
    recent: Vec<Presentation>,
    session: Session,
    room: Room,
    outputs: Outputs,
    monitors: Vec<Monitor>,
    dialog: Option<Dialog>,
    quick: Option<(Item, usize)>,
    dirty_presentation: bool,
    dirty_room: bool,
    error: Option<String>,
    preview_image: CueImage,
    live_image: CueImage,
    live_since: Instant,
    live_revision: u64,
    cue_density: workspace::CueDensity,
}

impl Operator {
    pub fn new(cc: &eframe::CreationContext<'_>, data_root: Option<PathBuf>) -> Self {
        theme::configure(&cc.egui_ctx);
        let mut operator = Self {
            store: None,
            presentation: None,
            recent: Vec::new(),
            session: Session::default(),
            room: Room::default(),
            outputs: Outputs::new(),
            monitors: outputs::monitors(),
            dialog: None,
            quick: None,
            dirty_presentation: false,
            dirty_room: false,
            error: None,
            preview_image: CueImage::default(),
            live_image: CueImage::default(),
            live_since: Instant::now(),
            live_revision: 0,
            cue_density: workspace::CueDensity::default(),
        };
        match data_root.map_or_else(Store::local, |path| Ok(Store::new(path))) {
            Ok(store) => {
                match store.load_room() {
                    Ok(room) => operator.room = room,
                    Err(error) => operator.error = Some(format!("Could not load room: {error}")),
                }
                operator.store = Some(store);
                operator.refresh_recent();
            }
            Err(error) => operator.error = Some(format!("Could not open local storage: {error}")),
        }
        operator
    }

    fn refresh_recent(&mut self) {
        if let Some(store) = &self.store {
            match store.recent() {
                Ok(recent) => self.recent = recent,
                Err(error) => {
                    self.error = Some(format!("Could not read recent presentations: {error}"));
                }
            }
        }
    }

    fn save_presentation(&mut self) -> bool {
        if !self.dirty_presentation {
            return true;
        }
        let Some(presentation) = &mut self.presentation else {
            return true;
        };
        let Some(store) = &self.store else {
            self.error = Some("Local storage is unavailable.".to_owned());
            return false;
        };
        match store.save(presentation) {
            Ok(()) => {
                self.error = None;
                self.dirty_presentation = false;
                self.refresh_recent();
                true
            }
            Err(error) => {
                self.error = Some(format!("Could not save presentation: {error}"));
                false
            }
        }
    }

    fn save_room(&mut self) {
        let Some(store) = &self.store else {
            self.error = Some("Local storage is unavailable.".to_owned());
            return;
        };
        match store.save_room(&self.room) {
            Ok(()) => {
                self.error = None;
                self.dirty_room = false;
            }
            Err(error) => self.error = Some(format!("Could not save room: {error}")),
        }
    }

    fn open_recent(&mut self, id: &str) {
        if !self.save_presentation() {
            return;
        }
        if let Some(store) = &self.store {
            match store.open(id) {
                Ok(presentation) => self.open(presentation),
                Err(error) => {
                    self.error = Some(format!("Could not open presentation: {error}"));
                    self.refresh_recent();
                }
            }
        }
    }

    fn open(&mut self, presentation: Presentation) {
        self.quick = None;
        self.session.clear_preview();
        self.presentation = Some(presentation);
        self.select(0, 0);
    }

    fn select(&mut self, item: usize, cue: usize) {
        if let Some(presentation) = &self.presentation
            && presentation
                .items
                .get(item)
                .is_some_and(|current| cue < current.cues.len())
        {
            self.quick = None;
            self.session.select(presentation, item, cue);
        }
    }

    fn select_quick(&mut self, cue: usize) {
        if let Some((item, index)) = &mut self.quick
            && let Some(cue_value) = item.cues.get(cue).cloned()
        {
            *index = cue;
            self.session.quick_preview(cue_value);
        }
    }

    fn stage_quick(&mut self, item: Item, cue: usize) {
        self.quick = Some((item, cue));
        self.select_quick(cue);
    }

    fn add_item(&mut self, item: Item) {
        if let Some(presentation) = &mut self.presentation {
            let index = presentation.items.len();
            presentation.items.push(item.new_occurrence());
            self.select(index, 0);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn replace_item(&mut self, index: usize, item: Item) {
        if let Some(presentation) = &mut self.presentation
            && let Some(previous) = presentation.items.get_mut(index)
        {
            previous.replace_song(item);
            self.select(index, 0);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn edit_countdown(&mut self, seconds: u32) {
        let Some((index, cue)) = self.session.selected else {
            return;
        };
        let Some(item) = self
            .presentation
            .as_mut()
            .and_then(|show| show.items.get_mut(index))
        else {
            return;
        };
        let Some(Content::Countdown { seconds: duration }) =
            item.cues.get_mut(cue).map(|cue| &mut cue.content)
        else {
            return;
        };
        if *duration != seconds {
            *duration = seconds;
            self.select(index, cue);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn move_item(&mut self, index: usize, offset: isize) {
        let Some(target) = index.checked_add_signed(offset) else {
            return;
        };
        let Some(presentation) = &mut self.presentation else {
            return;
        };
        if target < presentation.items.len() {
            presentation.items.swap(index, target);
            let cue = self.session.selected.map_or(0, |(_, cue)| cue);
            self.select(target, cue);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn remove_item(&mut self, index: usize) {
        let Some(presentation) = &mut self.presentation else {
            return;
        };
        if index < presentation.items.len() {
            presentation.items.remove(index);
            let next = index.min(presentation.items.len().saturating_sub(1));
            self.session.clear_preview();
            self.select(next, 0);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn step_preview(&mut self, offset: isize) {
        if let Some((_, cue)) = &self.quick {
            if let Some(next) = cue.checked_add_signed(offset) {
                self.select_quick(next);
            }
            return;
        }
        let Some(presentation) = &self.presentation else {
            return;
        };
        let mut cues = presentation
            .items
            .iter()
            .enumerate()
            .flat_map(|(item, value)| (0..value.cues.len()).map(move |cue| (item, cue)));
        let next = match (self.session.selected, offset.is_positive()) {
            (Some(selected), true) => cues.skip_while(|cue| *cue != selected).nth(1),
            (Some(selected), false) => cues.take_while(|cue| *cue != selected).last(),
            (None, _) => cues.next(),
        };
        if let Some((item, cue)) = next {
            self.select(item, cue);
        }
    }

    fn keyboard(&mut self, ctx: &Context) {
        if self.dialog.is_some() || egui::Popup::is_any_open(ctx) {
            return;
        }
        ctx.input_mut(|input| {
            let none = egui::Modifiers::NONE;
            let publish = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: Key::F5,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            });
            if publish && input.consume_key(none, Key::F5) && self.session.preview.is_some() {
                self.session.publish();
            }
            if input.consume_key(none, Key::F6) {
                self.dialog = Some(Dialog::scripture(true));
            }
            if input.consume_key(none, Key::PageUp) {
                self.session.step_live(-1);
            }
            if input.consume_key(none, Key::PageDown) {
                self.session.step_live(1);
            }
            if input.consume_key(none, Key::ArrowUp) {
                self.step_preview(-1);
            }
            if input.consume_key(none, Key::ArrowDown) {
                self.step_preview(1);
            }
        });
    }

    fn titlebar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("show-sure-header")
            .frame(panel(PANEL, 11))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    ui.label(RichText::new("ShowSure").size(22.0).strong());
                    if let Some(presentation) = &self.presentation {
                        ui.separator();
                        let title = RichText::new(&presentation.title).size(16.0).strong();
                        ui.add_sized(
                            [ui.available_width().min(228.0), 30.0],
                            Label::new(title).truncate(),
                        )
                        .on_hover_text(&presentation.title);
                    }
                    ui.add_space(6.0);
                    if let Some(presentation) = &self.presentation {
                        if ui.button("New Presentation").clicked() {
                            self.dialog = Some(Dialog::Presentation(NewPresentation::empty()));
                        }
                        let mut open = None;
                        ui.menu_button("Open Recent", |ui| {
                            if self.recent.is_empty() {
                                secondary(ui, "No saved presentations");
                            }
                            ScrollArea::vertical()
                                .id_salt("toolbar-recent")
                                .max_height(290.0)
                                .show(ui, |ui| {
                                    for recent in &self.recent {
                                        if ui.button(&recent.title).clicked() {
                                            open = Some(recent.id.clone());
                                            ui.close();
                                        }
                                    }
                                });
                        });
                        if ui.button("Duplicate Presentation").clicked() {
                            self.dialog = Some(Dialog::Presentation(NewPresentation::duplicate(
                                presentation,
                            )));
                        }
                        if let Some(id) = open {
                            self.open_recent(&id);
                        }
                        ui.add_space(6.0);
                    }
                    ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                        if ui.button("Outputs").clicked() {
                            self.monitors = outputs::monitors();
                            self.dialog = Some(Dialog::Outputs);
                        }
                    });
                });
            });
    }

    fn live_controls(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("show-sure-controls")
            .frame(panel(PANEL, 10))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let live_available =
                        self.session.live.is_some() || self.session.live_overlay.is_some();
                    let rehearse = self.session.rehearsal;
                    if ui
                        .add_enabled(live_available && !rehearse, Button::new("Blank outputs"))
                        .on_hover_text("Blank the live outputs")
                        .clicked()
                    {
                        self.session.blank();
                    }
                    if ui.selectable_label(rehearse, "Rehearse").clicked() {
                        self.session.rehearsal = !rehearse;
                    }
                    if self.session.rehearsal {
                        ui.label(RichText::new("Rehearsal · Preview only").color(ATTENTION));
                    }
                    ui.separator();
                    if ui
                        .button("Quick Scripture")
                        .on_hover_text("Look up a verse and stage it in Preview (F6)")
                        .clicked()
                    {
                        self.dialog = Some(Dialog::scripture(true));
                    }
                    if self.session.live_overlay.is_some()
                        && ui
                            .add_enabled(!self.session.rehearsal, Button::new("Clear overlay"))
                            .on_hover_text("Remove the live overlay and keep the current cue")
                            .clicked()
                    {
                        self.session.clear_overlay();
                    }
                    if ui
                        .add_enabled(
                            !self.session.rehearsal && self.outputs.obs_url().is_some(),
                            Button::new(if self.session.obs_clear {
                                "Restore OBS"
                            } else {
                                "Clear OBS"
                            }),
                        )
                        .on_hover_text("Controls the OBS Browser Source only")
                        .clicked()
                    {
                        if self.session.obs_clear {
                            self.session.restore_obs();
                        } else {
                            self.session.clear_obs();
                        }
                    }
                    if self.presentation.is_some() {
                        ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                            if self.dirty_presentation {
                                ui.label(RichText::new("Unsaved presentation").color(ATTENTION));
                                if ui.button("Retry autosave").clicked() {
                                    self.save_presentation();
                                }
                            } else {
                                secondary(ui, "Saved locally");
                            }
                        });
                    }
                });
                if let Some(error) = &self.error {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(error).color(ATTENTION));
                    });
                }
            });
    }

    fn start(&mut self, ui: &mut Ui) {
        ui.add_space(45.0);
        let width = ui.available_width().min(552.0);
        let left_margin = ((ui.available_width() - width) / 2.0 - 8.0).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(left_margin);
            card(PANEL, DIVIDER, 20).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((width - 42.0).max(200.0));
                    ui.heading("Presentations");
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if primary(ui, "New Presentation", true).clicked() {
                            self.dialog = Some(Dialog::Presentation(NewPresentation::empty()));
                        }
                        if ui
                            .add_enabled(
                                !self.recent.is_empty(),
                                Button::new("Duplicate Presentation"),
                            )
                            .clicked()
                            && let Some(source) = self.recent.first()
                        {
                            self.dialog =
                                Some(Dialog::Presentation(NewPresentation::duplicate(source)));
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new("Open Recent").strong());
                    if self.recent.is_empty() {
                        secondary(ui, "No saved presentations");
                    } else {
                        let mut open = None;
                        ScrollArea::vertical()
                            .id_salt("startup-recent")
                            .max_height((ui.available_height() - 60.0).clamp(76.0, 300.0))
                            .show(ui, |ui| {
                                for presentation in &self.recent {
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 36.0],
                                            Button::new(&presentation.title).truncate(),
                                        )
                                        .on_hover_text(&presentation.title)
                                        .clicked()
                                    {
                                        open = Some(presentation.id.clone());
                                    }
                                }
                            });
                        if let Some(id) = open {
                            self.open_recent(&id);
                        }
                    }
                });
            });
        });
    }

    fn prep_toolbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("service-toolbar")
            .frame(panel(RAIL, 8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ Add Song").clicked() {
                        self.dialog = Some(Dialog::Song(SongEditor::default()));
                    }
                    if ui.button("Scripture").clicked() {
                        self.dialog = Some(Dialog::scripture(false));
                    }
                    if ui.button("Add Media").clicked() {
                        self.add_media();
                    }
                    ui.menu_button("More", |ui| {
                        for (label, editor) in [
                            ("Announcement", ItemEditor::Announcement),
                            ("Speaker name", ItemEditor::Speaker),
                            ("Countdown", ItemEditor::Countdown),
                            ("Text slide", ItemEditor::Text),
                        ] {
                            if ui.button(label).clicked() {
                                self.dialog = Some(Dialog::item(editor));
                                ui.close();
                            }
                        }
                        if ui.button("Blank cue").clicked() {
                            self.add_item(Item::single("Blank", Content::Blank));
                            ui.close();
                        }
                    });
                });
            });
    }

    fn service_order(&mut self, ctx: &Context) {
        let width = (ctx.content_rect().width() * 0.175).clamp(182.0, 320.0);
        egui::SidePanel::left("service-order")
            .resizable(false)
            .exact_width(width)
            .frame(theme::rail().outer_margin(egui::Margin::symmetric(6, 3)))
            .show(ctx, |ui| {
                ui.label(RichText::new("Service order").size(18.0).strong());
                ui.separator();
                let Some(presentation) = &self.presentation else {
                    return;
                };
                let mut selection = None;
                let count = presentation.items.len();
                let selected = self.session.selected.map(|(index, _)| index);
                let live = self
                    .session
                    .live_selection(presentation)
                    .map(|(index, _)| index);
                if count == 0 {
                    secondary(ui, "Add a song, Scripture or media to start.");
                }
                ScrollArea::vertical()
                    .id_salt("service-items")
                    .max_height((ui.available_height() - 74.0).max(40.0))
                    .show(ui, |ui| {
                        for (index, item) in presentation.items.iter().enumerate() {
                            if workspace::service_row(
                                ui,
                                index,
                                item,
                                selected == Some(index),
                                live == Some(index),
                            )
                            .clicked()
                            {
                                selection = Some(index);
                            }
                        }
                    });
                if let Some(index) = selection {
                    self.select(index, 0);
                }
                if let Some((index, _)) = self.session.selected {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(index > 0, Button::new("Move up")).clicked() {
                            self.move_item(index, -1);
                        }
                        if ui
                            .add_enabled(index + 1 < count, Button::new("Move down"))
                            .clicked()
                        {
                            self.move_item(index, 1);
                        }
                        if let Some(presentation) = &self.presentation
                            && let Some(item) = presentation.items.get(index)
                            && item.original.is_some()
                            && ui.button("Edit lyrics").clicked()
                        {
                            self.dialog = Some(Dialog::Song(SongEditor::edit(index, item)));
                        }
                        if ui.button("Remove").clicked() {
                            self.dialog = Some(Dialog::Remove(index));
                        }
                    });
                }
            });
    }

    fn add_media(&mut self) {
        if let Some(item) = self.pick_media() {
            self.add_item(item);
        }
    }

    fn replace_media(&mut self) {
        if let Some((index, cue)) = self.session.selected
            && let Some(replacement) = self
                .pick_media()
                .and_then(|item| item.cues.into_iter().next())
            && let Some(item) = self
                .presentation
                .as_mut()
                .and_then(|show| show.items.get_mut(index))
            && let Some(existing) = item.cues.get_mut(cue)
        {
            existing.content = replacement.content;
            self.select(index, cue);
            self.dirty_presentation = true;
            self.save_presentation();
        }
    }

    fn pick_media(&mut self) -> Option<Item> {
        let path = rfd::FileDialog::new()
            .set_title("Add media to ShowSure")
            .add_filter(
                "Images and MP4 video",
                &["png", "jpg", "jpeg", "bmp", "webp", "mp4"],
            )
            .pick_file()?;
        let title = path
            .file_stem()
            .map_or_else(|| "Media".to_owned(), |stem| stem.to_string_lossy().into());
        let extension = path
            .extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase());
        let content = match extension.as_deref() {
            Some("mp4") => Content::Video { path },
            Some("png" | "jpg" | "jpeg" | "bmp" | "webp") => Content::Image { path },
            _ => {
                self.error = Some("Choose a PNG, JPEG, BMP, WebP or MP4 file.".to_owned());
                return None;
            }
        };
        Some(Item::single(title, content))
    }
}

impl eframe::App for Operator {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|input| input.viewport().close_requested()) && !self.save_presentation() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.keyboard(ctx);
        self.titlebar(ctx);
        if self.presentation.is_some() {
            self.prep_toolbar(ctx);
        }
        self.live_controls(ctx);
        if self.presentation.is_some() {
            self.service_order(ctx);
        }
        let workspace_open = self.presentation.is_some() || self.session.preview.is_some();
        if workspace_open {
            self.monitor_rail(ctx);
        }
        egui::CentralPanel::default()
            .frame(panel(BACKGROUND, 14))
            .show(ctx, |ui| {
                if workspace_open {
                    self.cue_workspace(ui);
                } else {
                    self.start(ui);
                }
            });
        self.show_dialog(ctx);
        self.outputs.update(ctx, &self.room, &self.session);
    }
}

#[derive(Default)]
struct CueImage {
    path: Option<PathBuf>,
    texture: Option<egui::TextureHandle>,
}

impl CueImage {
    fn for_cue(&mut self, ctx: &Context, cue: Option<&Cue>) -> Option<&egui::TextureHandle> {
        let path = cue.and_then(|cue| match &cue.content {
            Content::Image { path } => Some(path),
            _ => None,
        });
        if let Some(path) = path
            && self.path.as_ref() != Some(path)
        {
            self.path = Some(path.clone());
            self.texture = image::ImageReader::open(path)
                .ok()
                .and_then(|reader| reader.decode().ok())
                .map(|decoded| {
                    let thumb = decoded.thumbnail(1152, 648).into_rgba8();
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [thumb.width() as usize, thumb.height() as usize],
                        &thumb,
                    );
                    ctx.load_texture("cue-image", image, egui::TextureOptions::LINEAR)
                });
        }
        path.and(self.texture.as_ref())
    }
}

fn cue_excerpt(cue: &Cue) -> &str {
    match &cue.content {
        Content::Text { text, .. } | Content::Overlay { text, .. } => {
            text.lines().find(|line| !line.is_empty()).unwrap_or("")
        }
        Content::Image { .. } => "Image",
        Content::Video { .. } => "MP4 video",
        Content::Countdown { .. } => "Countdown",
        Content::Blank => "Blank",
    }
}

fn cue_card(
    ui: &mut Ui,
    label: &str,
    accent: Color32,
    cue: Option<&Cue>,
    overlay: Option<&Cue>,
    image: &mut CueImage,
    size: CueCardSize<'_>,
) {
    let full_width = ui.available_width();
    card(PANEL, DIVIDER, 10).show(ui, |ui| {
        ui.set_width((full_width - 22.0).max(90.0));
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).color(accent).size(16.0).strong());
            if let Some(detail) = size
                .detail
                .or_else(|| cue.map(|value| value.label.as_str()))
            {
                ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(detail).color(MUTED)).truncate())
                        .on_hover_text(detail);
                });
            }
        });
        let empty = if label.starts_with("Preview") {
            "Select a cue"
        } else {
            "No cue live"
        };
        cue_surface(ui, cue, overlay, image, size, empty);
    });
}

fn cue_surface(
    ui: &mut Ui,
    cue: Option<&Cue>,
    overlay: Option<&Cue>,
    image: &mut CueImage,
    size: CueCardSize<'_>,
    empty: &str,
) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), size.height), Sense::hover());
    if let Some(Cue {
        content: Content::Text { text, .. },
        ..
    }) = cue
    {
        response.on_hover_text(text);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10, INSET);
    if let Some(texture) = image.for_cue(ui.ctx(), cue) {
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x).min(rect.height() / size.y);
        painter.image(
            texture.id(),
            Rect::from_center_size(rect.center(), size * (scale * 0.97)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else if let Some(Content::Countdown { seconds }) = cue.map(|value| &value.content) {
        let remaining = size.countdown.unwrap_or(*seconds);
        let timer = if remaining >= 3600 {
            format!(
                "{:02}:{:02}:{:02}",
                remaining / 3600,
                remaining / 60 % 60,
                remaining % 60
            )
        } else {
            format!("{:02}:{:02}", remaining / 60, remaining % 60)
        };
        let font = (rect.height() * 0.34)
            .min(rect.width() / (timer.len() as f32 * 0.71))
            .clamp(19.0, 132.0);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            timer,
            FontId::monospace(font),
            TEXT,
        );
    } else {
        let (body, reference) = match cue.map(|item| &item.content) {
            Some(Content::Text { text, reference }) => (text.clone(), reference.clone()),
            Some(Content::Overlay { text, subtitle }) => (text.clone(), Some(subtitle.clone())),
            Some(Content::Video { path }) => (
                path.file_name()
                    .map_or_else(|| "MP4 video".into(), |name| name.to_string_lossy().into()),
                Some("MP4 video".to_owned()),
            ),
            Some(Content::Image { .. }) => ("Image unavailable".to_owned(), None),
            Some(Content::Blank | Content::Countdown { .. }) => (String::new(), None),
            None if overlay.is_some() => (String::new(), None),
            None => (empty.into(), None),
        };
        paint_cue_text(ui, rect, body, reference, cue.is_some());
    }
    if let Some(Cue {
        content: Content::Overlay { text, subtitle },
        ..
    }) = overlay
    {
        let overlay_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 9.0, rect.bottom() - 48.0),
            Pos2::new(rect.right() - 9.0, rect.bottom() - 9.0),
        );
        painter.rect_filled(overlay_rect, 4.0, PANEL);
        painter.line_segment(
            [overlay_rect.left_top(), overlay_rect.left_bottom()],
            Stroke::new(3.0_f32, ACCENT),
        );
        let font = TextStyle::Button.resolve(ui.style());
        painter.text(
            overlay_rect.left_top() + Vec2::new(10.0, 5.0),
            Align2::LEFT_TOP,
            text,
            font.clone(),
            TEXT,
        );
        painter.text(
            overlay_rect.left_bottom() + Vec2::new(10.0, -4.0),
            Align2::LEFT_BOTTOM,
            subtitle,
            font,
            MUTED,
        );
    }
}

struct CueCardSize<'a> {
    height: f32,
    countdown: Option<u32>,
    detail: Option<&'a str>,
}

fn output_thumbnail(
    ui: &mut Ui,
    cue: Option<&Cue>,
    overlay: Option<&Cue>,
    layout: Layout,
    transparent: bool,
) {
    let size = Vec2::new(ui.available_width().min(280.0), 78.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, INSET);
    if transparent {
        let cell = 12.0;
        let rows = (rect.height() / cell).ceil() as usize;
        let cols = (rect.width() / cell).ceil() as usize;
        for row in 0..rows {
            for col in (row % 2..cols).step_by(2) {
                let min = rect.min + Vec2::new(col as f32, row as f32) * cell;
                painter.rect_filled(
                    Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect),
                    0.0,
                    PANEL,
                );
            }
        }
    }
    let overlay_space = if overlay.is_some() { 18.0 } else { 0.0 };
    if let Some(cue) = cue {
        let sample = cue_excerpt(cue);
        if !sample.is_empty() {
            let text_bottom = rect.bottom() - overlay_space - 6.0;
            let text_height = match layout {
                Layout::Fullscreen => rect.height() - overlay_space - 12.0,
                Layout::LowerThird => 27.0,
            };
            let block = Rect::from_min_max(
                Pos2::new(rect.left() + 7.0, text_bottom - text_height),
                Pos2::new(rect.right() - 7.0, text_bottom),
            );
            if layout == Layout::LowerThird {
                painter.rect_filled(block, 3.0, INSET);
            }
            let text = painter.layout(
                sample.to_owned(),
                FontId::proportional(12.0),
                TEXT,
                block.width() - 10.0,
            );
            ui.painter_at(block).galley(
                Pos2::new(
                    block.center().x - text.size().x / 2.0,
                    (block.center().y - text.size().y / 2.0).max(block.top() + 2.0),
                ),
                text,
                TEXT,
            );
        }
    }
    if let Some(overlay) = overlay {
        let band = Rect::from_min_max(
            Pos2::new(rect.left() + 7.0, rect.bottom() - overlay_space - 3.0),
            Pos2::new(rect.right() - 7.0, rect.bottom() - 3.0),
        );
        painter.rect_filled(band, 3.0, Color32::from_rgb(22, 47, 79));
        ui.painter_at(band).text(
            band.left_center() + Vec2::new(6.0, 0.0),
            Align2::LEFT_CENTER,
            cue_excerpt(overlay),
            FontId::proportional(11.0),
            TEXT,
        );
    }
}

fn paint_cue_text(ui: &Ui, rect: Rect, body: String, reference: Option<String>, has_cue: bool) {
    let painter = ui.painter_at(rect);
    let color = if has_cue { TEXT } else { MUTED };
    let max_width = (rect.width() - 28.0).max(40.0);
    let reference = reference.filter(|reference| !reference.is_empty());
    let text_height = rect.height() - if reference.is_some() { 44.0 } else { 24.0 };
    let base = (rect.width() * 0.074).clamp(16.0, 44.0);
    let layout = |font, max_rows| {
        let mut job = egui::text::LayoutJob::simple(body.clone(), font, color, max_width);
        job.halign = Align::Center;
        job.wrap.max_rows = max_rows;
        painter.layout_job(job)
    };
    let galley = [base, base * 0.86, base * 0.72, (base * 0.58).max(12.0)]
        .into_iter()
        .map(|size| layout(FontId::proportional(size), usize::MAX))
        .find(|galley| galley.size().y <= text_height)
        .unwrap_or_else(|| {
            let font = FontId::proportional(12.0);
            let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
            let max_rows = (text_height / line_height).floor().max(1.0) as usize;
            layout(font, max_rows)
        });
    let center = rect.center() - Vec2::new(0.0, if reference.is_some() { 9.0 } else { 0.0 });
    let origin = center - galley.rect.center().to_vec2();
    painter.galley(
        Pos2::new(origin.x, origin.y.max(rect.top() + 8.0)),
        galley,
        color,
    );
    if let Some(reference) = reference {
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 9.0),
            Align2::CENTER_BOTTOM,
            reference,
            FontId::proportional(13.0),
            MUTED,
        );
    }
}
