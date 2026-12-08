mod dialogs;
mod navigation;
mod setup;
mod theme;
mod workspace;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, Color32, Context, FontId, Key, Pos2, Rect, Sense, Ui, Vec2,
};

use crate::core::{
    Content, Cue, ImageFit, Item, Presentation, Room, Session, SlideBackground, Store,
};
use crate::hymnal::Catalog;
use crate::outputs::{self, Monitor, Outputs};

use self::dialogs::{Dialog, ScriptureEditor};
use self::navigation::{LibraryFilter, Workspace};
use self::theme::{INSET, MUTED, TEXT};

pub struct Operator {
    store: Option<Store>,
    presentation: Option<Presentation>,
    recent: Vec<Presentation>,
    library: Vec<Item>,
    workspace: Workspace,
    library_open: bool,
    library_focus: bool,
    hymn_catalog: Catalog,
    library_filter: LibraryFilter,
    library_search: String,
    drawer: Option<ScriptureEditor>,
    show_monitors: bool,
    setup_page: setup::SetupPage,
    room_draft: Room,
    room_error: Option<String>,
    session: Session,
    room: Room,
    outputs: Outputs,
    monitors: Vec<Monitor>,
    dialog: Option<Dialog>,
    quick: Option<(Item, usize)>,
    dirty_presentation: bool,
    error: Option<String>,
    preview_image: CueImage,
    live_image: CueImage,
    live_since: Instant,
    live_revision: u64,
    slide_layout: workspace::SlideLayout,
    slide_size: f32,
}

impl Operator {
    pub fn new(cc: &eframe::CreationContext<'_>, data_root: Option<PathBuf>) -> Self {
        theme::configure(&cc.egui_ctx);
        let mut operator = Self {
            store: None,
            presentation: None,
            recent: Vec::new(),
            library: Vec::new(),
            workspace: Workspace::Show,
            library_open: false,
            library_focus: false,
            hymn_catalog: Catalog::default(),
            library_filter: LibraryFilter::All,
            library_search: String::new(),
            drawer: None,
            show_monitors: true,
            setup_page: setup::SetupPage::Outputs,
            room_draft: Room::default(),
            room_error: None,
            session: Session::default(),
            room: Room::default(),
            outputs: Outputs::new(cc),
            monitors: outputs::monitors(),
            dialog: None,
            quick: None,
            dirty_presentation: false,
            error: None,
            preview_image: CueImage::default(),
            live_image: CueImage::default(),
            live_since: Instant::now(),
            live_revision: 0,
            slide_layout: workspace::SlideLayout::default(),
            slide_size: 180.0,
        };
        match data_root.map_or_else(Store::local, |path| Ok(Store::new(path))) {
            Ok(store) => {
                match store.load_room() {
                    Ok(room) => operator.room = room,
                    Err(error) => operator.error = Some(format!("Could not load room: {error}")),
                }
                let last_opened = store.last_opened_playlist().ok().flatten();
                operator.store = Some(store);
                operator.refresh_recent();
                operator.room_draft = operator.room.clone();
                if let Some(presentation) = last_opened
                    .and_then(|id| operator.recent.iter().find(|playlist| playlist.id == id))
                    .or_else(|| operator.recent.first())
                    .cloned()
                {
                    operator.open(presentation);
                }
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
            match store.library() {
                Ok(library) => self.library = library,
                Err(error) => {
                    self.error = Some(format!("Could not read the library: {error}"));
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

    fn open_recent(&mut self, id: &str) {
        if !self.save_presentation() {
            return;
        }
        if let Some(store) = &self.store {
            match store.open(id) {
                Ok(presentation) => {
                    self.remember_playlist(&presentation.id);
                    self.open(presentation);
                }
                Err(error) => {
                    self.error = Some(format!("Could not open presentation: {error}"));
                    self.refresh_recent();
                }
            }
        }
    }

    fn remember_playlist(&mut self, id: &str) {
        if let Some(store) = &self.store
            && let Err(error) = store.remember_opened_playlist(id)
        {
            self.error = Some(format!("Could not remember the current playlist: {error}"));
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
            self.library_open = false;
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
            let cue = self
                .session
                .selected
                .filter(|(item, _)| *item == index)
                .map_or(0, |(_, cue)| cue);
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
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::F6)) {
            self.open_scripture_drawer();
            return;
        }
        if self.drawer.is_some()
            && self.workspace == Workspace::Show
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.drawer = None;
            return;
        }
        if ctx
            .memory(|memory| memory.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
        {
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
            if input.consume_key(none, Key::PageUp) {
                self.session.step_live(-1);
            }
            if input.consume_key(none, Key::PageDown) {
                self.session.step_live(1);
            }
            if self.workspace != Workspace::Setup && input.consume_key(none, Key::ArrowUp) {
                self.step_preview(-1);
            }
            if self.workspace != Workspace::Setup && input.consume_key(none, Key::ArrowDown) {
                self.step_preview(1);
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
        self.navigation(ctx);
        self.save_status(ctx);
        let countdown = self.countdown_remaining(ctx);
        match self.workspace {
            Workspace::Show => self.show_workspace(ctx, countdown),
            Workspace::Edit => self.edit_workspace(ctx),
            Workspace::Setup => self.setup_workspace(ctx),
        }
        self.show_dialog(ctx);
        self.outputs.update(ctx, &self.room, &self.session);
    }
}

#[derive(Default)]
struct CueImage {
    textures: VecDeque<(PathBuf, Option<egui::TextureHandle>)>,
}

impl CueImage {
    fn for_cue(&mut self, ctx: &Context, cue: Option<&Cue>) -> Option<&egui::TextureHandle> {
        match &cue?.content {
            Content::Image { path } => self.for_path(ctx, path),
            _ => None,
        }
    }

    fn for_path(&mut self, ctx: &Context, path: &Path) -> Option<&egui::TextureHandle> {
        const MAX_TEXTURES: usize = 12;
        if let Some(index) = self.textures.iter().position(|(cached, _)| cached == path) {
            if index > 0
                && let Some(entry) = self.textures.remove(index)
            {
                self.textures.push_front(entry);
            }
        } else {
            if self.textures.len() == MAX_TEXTURES {
                self.textures.pop_back();
            }
            let texture = image::ImageReader::open(path)
                .and_then(image::ImageReader::with_guessed_format)
                .ok()
                .and_then(|mut reader| {
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(8192);
                    limits.max_image_height = Some(8192);
                    reader.limits(limits);
                    reader.decode().ok()
                })
                .map(|decoded| {
                    let thumb = decoded.thumbnail(1152, 648).into_rgba8();
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(
                        [thumb.width() as usize, thumb.height() as usize],
                        &thumb,
                    );
                    ctx.load_texture("slide-image", pixels, egui::TextureOptions::LINEAR)
                });
            self.textures.push_front((path.to_path_buf(), texture));
        }
        self.textures.front()?.1.as_ref()
    }
}

fn paint_checkerboard(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_gray(22));
    let cell = (rect.width() / 32.0).clamp(7.0, 20.0);
    for row in 0..(rect.height() / cell).ceil() as usize {
        for col in (row % 2..(rect.width() / cell).ceil() as usize).step_by(2) {
            let min = rect.min + Vec2::new(col as f32, row as f32) * cell;
            painter.rect_filled(
                Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect),
                0.0,
                Color32::from_gray(31),
            );
        }
    }
}

fn paint_preview_image(
    painter: &egui::Painter,
    rect: Rect,
    image: &egui::TextureHandle,
    fit: ImageFit,
    opacity: u8,
) {
    let image_size = image.size_vec2();
    let scale = rect.size() / image_size;
    let scale = match fit {
        ImageFit::Contain => scale.x.min(scale.y),
        ImageFit::Cover => scale.x.max(scale.y),
    };
    painter.image(
        image.id(),
        Rect::from_center_size(rect.center(), image_size * scale),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::from_white_alpha(opacity),
    );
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

fn cue_surface(ui: &mut Ui, cue: Option<&Cue>, images: &mut CueImage, height: f32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    if let Some(cue) = cue {
        if let Content::Text { text, .. } = &cue.content {
            response.on_hover_text(text);
        }
        let ratio = cue.canvas.width as f32 / cue.canvas.height as f32;
        let width = rect.width().min(rect.height() * ratio);
        let area = Rect::from_center_size(rect.center(), Vec2::new(width, width / ratio));
        paint_slide_preview(ui, area, cue, images);
    } else {
        ui.painter().rect_filled(rect, 8, INSET);
        paint_cue_text(ui, rect, "Select a slide".to_owned(), None, false);
    }
}

fn paint_slide_preview(ui: &Ui, rect: Rect, cue: &Cue, images: &mut CueImage) {
    if !rect.is_positive() || !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    paint_slide_backdrop(ui, rect, cue, images);
    let (body, reference) = match &cue.content {
        Content::Image { path } => {
            if let Some(texture) = images.for_path(ui.ctx(), path) {
                paint_preview_image(&painter, rect, texture, ImageFit::Contain, 255);
                return;
            }
            ("Image unavailable".into(), None)
        }
        Content::Text { text, reference } => (text.clone(), reference.clone()),
        Content::Overlay { text, subtitle } => (text.clone(), Some(subtitle.clone())),
        Content::Video { path } => (
            path.file_name()
                .map_or_else(|| "MP4 video".into(), |name| name.to_string_lossy().into()),
            Some("MP4 video".to_owned()),
        ),
        Content::Countdown { seconds } => {
            let timer = if *seconds >= 3600 {
                format!(
                    "{:02}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                )
            } else {
                format!("{:02}:{:02}", seconds / 60, seconds % 60)
            };
            let font = (rect.height() * 0.34)
                .min(rect.width() / (timer.len() as f32 * 0.71))
                .max(12.0);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                timer,
                FontId::monospace(font),
                TEXT,
            );
            return;
        }
        Content::Blank => return,
    };
    paint_cue_text(ui, rect, body, reference, true);
}

fn paint_slide_backdrop(ui: &Ui, rect: Rect, cue: &Cue, images: &mut CueImage) {
    let painter = ui.painter_at(rect);
    if matches!(cue.content, Content::Video { .. }) {
        painter.rect_filled(rect, 0.0, INSET);
    } else {
        paint_checkerboard(&painter, rect);
    }
    for background in &cue.backgrounds {
        match background {
            SlideBackground::Color([r, g, b, a]) => {
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(*r, *g, *b, *a));
            }
            SlideBackground::Image { path, fit, opacity } => {
                if let Some(texture) = images.for_path(ui.ctx(), path) {
                    paint_preview_image(&painter, rect, texture, *fit, *opacity);
                }
            }
        }
    }
}

fn paint_cue_text(ui: &Ui, rect: Rect, body: String, reference: Option<String>, has_cue: bool) {
    let painter = ui.painter_at(rect);
    let color = if has_cue { TEXT } else { MUTED };
    let padding = (rect.height() * 0.07).clamp(4.0, 14.0);
    let max_width = (rect.width() - padding * 2.0).max(1.0);
    let reference = reference.filter(|reference| !reference.is_empty());
    let reference_size = (rect.height() * 0.1).clamp(8.0, 13.0);
    let footer_height = if reference.is_some() {
        reference_size + padding
    } else {
        0.0
    };
    let text_height = (rect.height() - padding * 2.0 - footer_height).max(1.0);
    let base = (rect.width() * 0.075).clamp(11.0, 52.0);
    let layout = |font, max_rows| {
        let mut job = egui::text::LayoutJob::simple(body.clone(), font, color, max_width);
        job.halign = Align::Center;
        job.wrap.max_rows = max_rows;
        painter.layout_job(job)
    };
    let galley = [base, base * 0.86, base * 0.72, (base * 0.58).max(10.0)]
        .into_iter()
        .map(|size| layout(FontId::proportional(size), usize::MAX))
        .find(|galley| galley.size().y <= text_height)
        .unwrap_or_else(|| {
            let font = FontId::proportional(10.0);
            let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
            let max_rows = (text_height / line_height).floor().max(1.0) as usize;
            layout(font, max_rows)
        });
    let center = rect.center() - Vec2::new(0.0, footer_height * 0.5);
    let origin = center - galley.rect.center().to_vec2();
    painter.galley(
        Pos2::new(origin.x, origin.y.max(rect.top() + padding)),
        galley,
        color,
    );
    if let Some(reference) = reference {
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - padding),
            Align2::CENTER_BOTTOM,
            reference,
            FontId::proportional(reference_size),
            MUTED,
        );
    }
}

#[cfg(test)]
mod desktop_tests;
