use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Color32, FontId, Pos2, Rect, TextureHandle, TextureOptions, Vec2, ViewportId,
    text::LayoutJob,
};

use crate::core::{Content, Cue, Layout, Room, Session};

mod obs;
mod windows;

pub use windows::{Monitor, monitors};

const DISPLAY_POLL: Duration = Duration::from_millis(180);
const VIDEO_WITH_OVERLAY: f32 = 0.83;
const OVERLAY_BG: Color32 = Color32::from_rgb(15, 25, 43);
const OVERLAY_ACCENT: Color32 = Color32::from_rgb(126, 175, 255);
const WHITE: Color32 = Color32::from_rgb(244, 247, 251);

pub struct Outputs {
    obs: Option<obs::ObsServer>,
    obs_port: Option<u16>,
    pending_obs: Option<TcpListener>,
    obs_key: Option<ObsKey>,
    obs_status: String,
    operator_window: Option<::windows::Win32::Foundation::HWND>,
    projector_requested: bool,
    projector_verified: bool,
    projector_status: String,
    projector_title: String,
    target_display: Option<Monitor>,
    last_display_check: Option<Instant>,
    last_live_revision: Option<u64>,
    started: Instant,
    started_ms: u64,
    image: Option<TextureHandle>,
    media_error: Option<String>,
    video: Option<windows::VideoPlayer>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ObsKey {
    revision: u64,
    overlay_revision: u64,
    layout: Layout,
    cleared: bool,
}

impl Outputs {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            obs: None,
            obs_port: None,
            pending_obs: None,
            obs_key: None,
            obs_status: "OBS source starting".into(),
            operator_window: windows::operator_window(cc),
            projector_requested: false,
            projector_verified: false,
            projector_status: "Projector closed".into(),
            projector_title: format!("ShowSure Projector · {}", std::process::id()),
            target_display: None,
            last_display_check: None,
            last_live_revision: None,
            started: Instant::now(),
            started_ms: 0,
            image: None,
            media_error: None,
            video: None,
        }
    }

    pub fn set_projector_open(&mut self, open: bool) {
        if open {
            self.projector_requested = true;
            self.last_display_check = None;
            self.media_error = None;
            self.projector_status = "Opening projector".into();
        } else {
            self.close_projector("Projector closed");
        }
    }

    pub fn projector_open(&self) -> bool {
        self.projector_requested
    }

    pub fn projector_showing(&self) -> bool {
        self.projector_verified
    }

    pub fn projector_media_error(&self) -> bool {
        self.media_error.is_some()
    }

    pub fn projector_status(&self) -> &str {
        &self.projector_status
    }

    pub fn obs_status(&self) -> &str {
        &self.obs_status
    }

    pub fn obs_url(&self) -> Option<String> {
        self.obs
            .as_ref()
            .filter(|server| server.running())
            .map(obs::ObsServer::url)
    }

    pub fn disarm_browser(&mut self, port: u16, listener: TcpListener) {
        self.obs_port = Some(port);
        self.obs = None;
        self.obs_key = None;
        self.pending_obs = Some(listener);
        self.obs_status = "Browser Output stopped · Start Browser to activate the new port".into();
    }

    pub fn start_browser(&mut self, port: u16) {
        self.obs_port = Some(port);
        self.obs_key = None;
        let candidate = self.pending_obs.take().map_or_else(
            || obs::ObsServer::start(port),
            obs::ObsServer::from_listener,
        );
        match candidate {
            Ok(server) => self.obs = Some(server),
            Err(error) => {
                self.obs_status = format!("Browser port {port} unavailable · {error}");
            }
        }
    }

    pub fn update(&mut self, ctx: &egui::Context, room: &Room, session: &Session) {
        if self.last_live_revision != Some(session.revision) {
            self.last_live_revision = Some(session.revision);
            self.started = Instant::now();
            self.started_ms = unix_millis();
            self.image = None;
            self.media_error = None;
            self.video = None;
        }

        self.update_obs(room, session);
        if self.projector_requested {
            self.update_projector(ctx, room, session);
        }
    }

    fn update_obs(&mut self, room: &Room, session: &Session) {
        if self.obs_port != Some(room.obs_port) {
            self.start_browser(room.obs_port);
        }
        let Some(server) = self.obs.as_ref() else {
            return;
        };
        if !server.running() {
            self.obs_status = "OBS source disconnected".into();
            return;
        }
        let key = ObsKey {
            revision: session.revision,
            overlay_revision: session.overlay_revision,
            layout: room.obs_layout,
            cleared: session.obs_clear,
        };
        if self.obs_key != Some(key) {
            self.obs_key = Some(key);
            let media_key = format!("{}-{}", self.started_ms, session.revision);
            server.publish(obs::Snapshot::from_live(
                session.live.as_ref(),
                session.live_overlay.as_ref(),
                room.obs_layout,
                session.obs_clear,
                self.started_ms,
                &media_key,
            ));
            self.obs_status = if session.obs_clear {
                "OBS cleared".into()
            } else {
                "OBS source ready".into()
            };
        }
    }

    fn close_projector(&mut self, status: &str) {
        self.projector_requested = false;
        self.projector_verified = false;
        self.projector_status = status.to_owned();
        self.target_display = None;
        self.video = None;
        self.image = None;
        self.media_error = None;
        if let Some(window) = windows::find_projector(&self.projector_title) {
            windows::hide(window);
        }
    }

    fn update_projector(&mut self, ctx: &egui::Context, room: &Room, session: &Session) {
        let Some(id) = room.projector_monitor.as_deref() else {
            self.close_projector("Choose a projector display");
            return;
        };
        if self
            .target_display
            .as_ref()
            .is_some_and(|display| display.id != id)
        {
            self.close_projector("Projector target changed · open projector to use it");
            return;
        }
        if self
            .last_display_check
            .is_none_or(|checked| checked.elapsed() >= DISPLAY_POLL)
        {
            self.last_display_check = Some(Instant::now());
            let display = monitors().into_iter().find(|display| display.id == id);
            let Some(display) = display else {
                self.close_projector("Projector display disconnected");
                return;
            };
            if self
                .target_display
                .as_ref()
                .is_some_and(|target| target.handle != display.handle)
            {
                self.close_projector("Projector display changed · open projector to use it");
                return;
            }
            self.target_display = Some(display);
        }
        if let Some(target) = &self.target_display {
            match self.operator_window.and_then(windows::window_monitor) {
                Some(operator_display) if operator_display != target.handle => {}
                Some(_) => {
                    self.close_projector("Physical Display must use a separate monitor");
                    return;
                }
                None => {
                    self.close_projector("Could not verify the operator monitor");
                    return;
                }
            }
        }
        ctx.request_repaint_after(DISPLAY_POLL);

        let cue = session.live.as_ref();
        let overlay = session.live_overlay.as_ref();
        let mut verified = false;
        if let Some(window) = windows::find_projector(&self.projector_title)
            && let Some(display) = self.target_display.as_ref()
        {
            if let Err(error) = windows::target(window, display) {
                self.close_projector(&error);
                return;
            }
            verified = true;
            let display_label = display.label.clone();
            self.prepare_media(ctx, window, cue, overlay.is_some());
            self.projector_status = self.media_error.clone().unwrap_or(display_label);
        }

        self.projector_verified = verified;
        let mut close = false;
        // The eframe viewport must start hidden. Win32 verifies the physical monitor before showing it.
        let builder = egui::ViewportBuilder::default()
            .with_title(&self.projector_title)
            .with_visible(false)
            .with_decorations(false)
            .with_resizable(false)
            .with_active(false)
            .with_inner_size([800.0, 450.0]);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("showsure-projector"),
            builder,
            |ctx, class| {
                if class == egui::ViewportClass::Embedded {
                    close = true;
                    return;
                }
                close = ctx.input(|input| {
                    input.viewport().close_requested() || input.key_pressed(egui::Key::Escape)
                });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(Color32::BLACK))
                    .show(ctx, |ui| {
                        if verified && !close {
                            self.draw_projector(ui, cue, overlay, room.projector_layout);
                        }
                    });
            },
        );
        if close {
            self.close_projector("Projector closed");
        }
    }

    fn prepare_media(
        &mut self,
        ctx: &egui::Context,
        window: ::windows::Win32::Foundation::HWND,
        cue: Option<&Cue>,
        overlay: bool,
    ) {
        if self.media_error.is_some() {
            return;
        }
        let result = match cue.map(|cue| &cue.content) {
            Some(Content::Image { path }) if self.image.is_none() => {
                load_image(ctx, path).map(|texture| self.image = Some(texture))
            }
            Some(Content::Video { path }) => {
                let split = if overlay { VIDEO_WITH_OVERLAY } else { 1.0 };
                if let Some(video) = &mut self.video {
                    video.resize(window, split)
                } else {
                    windows::VideoPlayer::start(window, path, split)
                        .map(|video| self.video = Some(video))
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.video = None;
            self.media_error = Some(format!("Projector media · {error}"));
        }
    }

    fn draw_projector(
        &self,
        ui: &egui::Ui,
        cue: Option<&Cue>,
        overlay: Option<&Cue>,
        layout: Layout,
    ) {
        let screen = ui.max_rect();
        let painter = ui.painter();
        let overlay = overlay.and_then(|cue| match &cue.content {
            Content::Overlay { text, subtitle } => Some((text.as_str(), subtitle.as_str())),
            _ => None,
        });
        let frame = if overlay.is_some() {
            Rect::from_min_max(
                screen.min,
                Pos2::new(
                    screen.right(),
                    screen.top() + screen.height() * VIDEO_WITH_OVERLAY,
                ),
            )
        } else {
            screen
        };

        if let Some(content) = cue.map(|cue| &cue.content) {
            match content {
                Content::Text { text, reference } => {
                    paint_slide(painter, frame, layout, text, reference.as_deref())
                }
                Content::Image { .. } => {
                    if let Some(image) = &self.image {
                        let size = image.size_vec2();
                        let scale = (frame.width() / size.x).min(frame.height() / size.y);
                        let destination = Rect::from_center_size(frame.center(), size * scale);
                        painter.image(
                            image.id(),
                            destination,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
                Content::Countdown { seconds } => {
                    let remaining =
                        u64::from(*seconds).saturating_sub(self.started.elapsed().as_secs());
                    paint_slide(
                        painter,
                        frame,
                        layout,
                        &format!("{}:{:02}", remaining / 60, remaining % 60),
                        None,
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(200));
                }
                _ => {}
            }
        }

        if let Some((name, subtitle)) = overlay {
            let area = Rect::from_min_max(Pos2::new(screen.left(), frame.bottom()), screen.max);
            paint_overlay(painter, area, name, subtitle);
        }
    }
}

fn load_image(ctx: &egui::Context, path: &Path) -> Result<TextureHandle, String> {
    let mut reader = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    let texture_limit = ctx.input(|input| input.max_texture_side).min(8192);
    limits.max_image_width = Some(texture_limit as u32);
    limits.max_image_height = Some(texture_limit as u32);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Ok(ctx.load_texture("showsure-projector-image", image, TextureOptions::LINEAR))
}

pub(crate) fn paint_slide(
    painter: &egui::Painter,
    frame: Rect,
    layout: Layout,
    text: &str,
    reference: Option<&str>,
) {
    let lower_third = layout == Layout::LowerThird;
    let safe = frame.shrink2(Vec2::new(frame.width() * 0.09, frame.height() * 0.09));
    let area = if lower_third {
        Rect::from_min_max(
            Pos2::new(safe.left(), safe.top() + safe.height() * 0.42),
            safe.max,
        )
    } else {
        safe
    };
    let size = frame.height() * if lower_third { 0.069 } else { 0.103 };
    let size = if reference.is_none() {
        preserve_lyric_lines(painter, text, area.width(), size)
    } else {
        size
    };
    let footer_size = (size * 0.43).max(8.0);
    let mut footer_height = 0.0;
    let footer = reference
        .filter(|reference| !reference.is_empty())
        .map(|reference| {
            let footer = fitting_text(
                painter,
                reference,
                area.width(),
                area.height() * 0.22,
                footer_size,
                OVERLAY_ACCENT,
            );
            footer_height = footer.size().y + area.height() * 0.035;
            footer
        });
    let galley = fitting_text(
        painter,
        text,
        area.width(),
        area.height() - footer_height,
        size,
        WHITE,
    );
    let group_height = galley.size().y + footer_height;
    let top = if lower_third {
        area.bottom() - group_height
    } else {
        area.center().y - group_height * 0.5
    };
    if lower_third {
        let padding = frame.height() * 0.02;
        let panel = Rect::from_min_max(
            Pos2::new(area.left(), top),
            Pos2::new(area.right(), area.bottom()),
        )
        .expand(padding);
        painter.rect_filled(panel, 8.0, OVERLAY_BG);
    }
    paint_centered(painter, galley.clone(), area.center().x, top, WHITE);
    if let Some(footer) = footer {
        paint_centered(
            painter,
            footer,
            area.center().x,
            top + galley.size().y + area.height() * 0.035,
            OVERLAY_ACCENT,
        );
    }
}

pub(crate) fn paint_overlay(painter: &egui::Painter, area: Rect, name: &str, subtitle: &str) {
    let rect = area.shrink2(Vec2::new(area.width() * 0.16, area.height() * 0.14));
    painter.rect_filled(rect, 6.0, OVERLAY_BG);
    let edge = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.left() + area.height() * 0.035, rect.bottom()),
    );
    painter.rect_filled(edge, 2.0, OVERLAY_ACCENT);
    let subtitle_height = if subtitle.is_empty() {
        0.0
    } else {
        rect.height() * 0.32
    };
    let name = fitting_text(
        painter,
        name,
        rect.width() * 0.90,
        rect.height() * 0.86 - subtitle_height,
        rect.height() * 0.47,
        WHITE,
    );
    let name_height = name.size().y;
    let y = rect.center().y - (name_height + subtitle_height) * 0.5;
    paint_centered(painter, name, rect.center().x, y, WHITE);
    if subtitle_height > 0.0 {
        let subtitle = fitting_text(
            painter,
            subtitle,
            rect.width() * 0.90,
            subtitle_height,
            rect.height() * 0.24,
            OVERLAY_ACCENT,
        );
        paint_centered(
            painter,
            subtitle,
            rect.center().x,
            y + name_height,
            OVERLAY_ACCENT,
        );
    }
}

pub(crate) fn install_projector_font(fonts: &mut egui::FontDefinitions) {
    let mut projector_fonts = fonts.families[&egui::FontFamily::Proportional].clone();
    if let Some(windows) = std::env::var_os("WINDIR")
        && let Ok(bytes) =
            std::fs::read(std::path::PathBuf::from(windows).join("Fonts/segoeui.ttf"))
    {
        fonts
            .font_data
            .insert("Segoe UI".into(), egui::FontData::from_owned(bytes).into());
        projector_fonts.insert(0, "Segoe UI".into());
    }
    fonts
        .families
        .insert(projector_font(13.0).family, projector_fonts);
}

fn projector_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("Projector".into()))
}

fn fitting_text(
    painter: &egui::Painter,
    text: &str,
    width: f32,
    height: f32,
    mut size: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    loop {
        let mut job = LayoutJob::simple(text.to_owned(), projector_font(size), color, width);
        job.halign = Align::Center;
        let galley = painter.layout_job(job);
        if galley.size().y <= height || size <= 7.0 {
            return galley;
        }
        size *= 0.91;
    }
}

fn preserve_lyric_lines(painter: &egui::Painter, text: &str, width: f32, size: f32) -> f32 {
    let unwrapped = painter.layout(text.to_owned(), projector_font(size), WHITE, f32::INFINITY);
    // Give the original lines room for glyph rounding while retaining readable text for long lines.
    size * (width * 0.98 / unwrapped.size().x.max(1.0)).clamp(0.74, 1.0)
}

fn paint_centered(
    painter: &egui::Painter,
    galley: std::sync::Arc<egui::Galley>,
    x: f32,
    y: f32,
    color: Color32,
) {
    let origin = Pos2::new(x - galley.rect.center().x, y - galley.rect.top());
    painter.galley(origin, galley, color);
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projector_preserves_lyric_lines_and_wraps_scripture_between_words() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        install_projector_font(&mut fonts);
        ctx.set_fonts(fonts);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let lyrics = "Carry our prayer into the morning\nLet the weary find a home";
            let starting_size = 148.0;
            let width = painter
                .layout(lyrics.to_owned(), projector_font(starting_size), WHITE, f32::INFINITY)
                .size().x * 0.88;
            let lyric_size = preserve_lyric_lines(&painter, lyrics, width, starting_size);
            let lyric_galley = fitting_text(&painter, lyrics, width, 700.0, lyric_size, WHITE);
            let lines: Vec<_> = lyric_galley.rows.iter().map(|row| row.text()).collect();
            assert_eq!(lines, lyrics.lines().collect::<Vec<_>>());

            let scripture = "I will both lay myself down in peace, and sleep; for you alone, Lord, make me live in safety.";
            let verse_galley = fitting_text(&painter, scripture, 500.0, 400.0, 47.0, WHITE);
            let lines: Vec<_> = verse_galley.rows.iter().map(|row| row.text()).collect();
            assert!(lines.len() > 1);
            assert_eq!(lines.join(" ").split_whitespace().collect::<Vec<_>>(), scripture.split_whitespace().collect::<Vec<_>>());
        });
    }
}
