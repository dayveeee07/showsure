use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontId, Id, Label, Pos2, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
    text::LayoutJob,
};

use crate::core::{Content, Cue, Item, Layout};

use super::dialogs::{CueTextEditor, Dialog, SongEditor};
use super::theme::{
    self, ACCENT, ACTIVE, ATTENTION, BACKGROUND, DIVIDER, ELEVATED, INSET, Icon, MUTED, PANEL,
    SELECTED, TEXT, focus_outline, glyph, icon_button, paint_icon, panel, primary, secondary,
};
use super::{
    CueImage, Operator, cue_excerpt, cue_surface, paint_checkerboard, paint_cue_text,
    paint_slide_backdrop, paint_slide_preview,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SlideLayout {
    #[default]
    Grid,
    List,
}

impl Operator {
    pub(super) fn cue_workspace(&mut self, ui: &mut Ui) {
        let (item, selected, key) = if let Some((item, index)) = &self.quick {
            (Some(item), *index, Id::new(("quick", &item.title)))
        } else if let (Some(presentation), Some((item, cue))) =
            (&self.presentation, self.session.selected)
        {
            (
                presentation.items.get(item),
                cue,
                Id::new((&presentation.id, item)),
            )
        } else {
            (None, 0, Id::new("no-item"))
        };
        let Some(item) = item else {
            ui.heading("Slides");
            secondary(
                ui,
                "Select a playlist item or look up a verse with Quick Scripture.",
            );
            return;
        };
        let live_cue = self
            .presentation
            .as_ref()
            .and_then(|presentation| self.session.live_selection(presentation))
            .filter(|(active_item, _)| {
                self.session
                    .selected
                    .is_some_and(|(item, _)| item == *active_item)
            })
            .map(|(_, cue)| cue);

        ui.horizontal(|ui| {
            glyph(ui, item_icon(item), 24.0, ACCENT);
            ui.add(Label::new(RichText::new(&item.title).font(theme::semibold(20.0))).truncate())
                .on_hover_text(&item.title);
        });
        ui.horizontal_wrapped(|ui| {
            secondary(ui, format!("{} · {}", item_kind(item), count_slides(item)));
            if item.cues.len() > 1 {
                ui.separator();
                for (layout, icon, label) in [
                    (SlideLayout::Grid, Icon::Grid, "Grid"),
                    (SlideLayout::List, Icon::List, "List"),
                ] {
                    let button = icon_button(ui, icon, label, self.slide_layout == layout, true);
                    #[cfg(test)]
                    if layout == SlideLayout::List {
                        super::desktop_tests::record_target(&button, "slide-list");
                    }
                    if button.clicked() {
                        self.slide_layout = layout;
                    }
                }
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = 86.0;
                    let slider = ui
                        .add(
                            egui::Slider::new(&mut self.slide_size, 120.0..=460.0)
                                .text("Preview size")
                                .show_value(false),
                        )
                        .on_hover_text("Adjust slide previews in Show");
                    #[cfg(test)]
                    super::desktop_tests::record_target(&slider, "slide-size");
                    let _ = slider;
                });
            } else if live_cue == Some(0) {
                ui.label(
                    RichText::new("Live · Selected")
                        .font(theme::medium(12.0))
                        .color(ACTIVE),
                );
            } else {
                ui.label(
                    RichText::new("Selected")
                        .font(theme::medium(12.0))
                        .color(ACCENT),
                );
            }
        });
        ui.add_space(8.0);
        if item.cues.len() == 1 {
            let cue = item.cues[0].clone();
            self.single_cue_workspace(ui, &cue);
            return;
        }

        let gap = ui.spacing().item_spacing.x;
        let available = ui.available_width().max(1.0);
        let thumb_width = self.slide_size.min(available);
        let (columns, size) = match self.slide_layout {
            SlideLayout::Grid => (
                (((available + gap) / (thumb_width + gap)).floor() as usize).max(1),
                Vec2::new(thumb_width, thumb_width * 9.0 / 16.0 + 25.0),
            ),
            SlideLayout::List => (
                1,
                Vec2::new(available, (thumb_width * 0.30).clamp(69.0, 134.0)),
            ),
        };
        let focus_key = ui.id().with("cue-focus");
        let selection = (
            key,
            selected,
            columns,
            size.y.to_bits(),
            self.slide_layout == SlideLayout::List,
        );
        let reveal = ui.data_mut(|data| {
            let previous = data.get_temp::<(Id, usize, usize, u32, bool)>(focus_key);
            data.insert_temp(focus_key, selection);
            previous != Some(selection)
        });
        let mut chosen = None;
        ScrollArea::vertical()
            .id_salt(key)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row, cues) in item.cues.chunks(columns).enumerate() {
                    ui.horizontal(|ui| {
                        for (column, cue) in cues.iter().enumerate() {
                            let index = row * columns + column;
                            let label = item.slide_label(index);
                            let response = cue_tile(
                                ui,
                                SlideTile {
                                    size,
                                    index,
                                    label: label.as_ref(),
                                    cue,
                                    selected: index == selected,
                                    live: live_cue == Some(index),
                                    layout: self.slide_layout,
                                },
                                &mut self.preview_image,
                            );
                            if reveal && index == selected {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                chosen = Some(index);
                            }
                        }
                    });
                }
            });
        if let Some(cue) = chosen {
            if let Some((item, _)) = self.session.selected {
                self.select(item, cue);
            } else {
                self.select_quick(cue);
            }
        }
    }

    fn single_cue_workspace(&mut self, ui: &mut Ui, cue: &Cue) {
        let available = ui.available_width();
        let ratio = cue.canvas.width as f32 / cue.canvas.height as f32;
        let width = available.min((ui.available_height() * ratio).max(120.0));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space((available - width) * 0.5);
            ui.vertical(|ui| {
                ui.set_width(width);
                cue_surface(ui, Some(cue), &mut self.preview_image, width / ratio);
            });
        });
    }

    pub(super) fn show_workspace(&mut self, ctx: &Context, countdown: Option<u32>) {
        self.show_toolbar(ctx);
        self.playlist_rail(ctx);
        if self.show_monitors {
            let width = (ctx.content_rect().width() * 0.21).clamp(204.0, 306.0);
            egui::SidePanel::right("show-monitors")
                .resizable(false)
                .exact_width(width)
                .frame(panel(PANEL, 12))
                .show(ctx, |ui| {
                    let available = ui.available_height();
                    let height = if available < 460.0 {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ((available - 204.0) / 3.0).clamp(48.0, 90.0)
                    } else {
                        ((available - 248.0) / 3.0).clamp(60.0, 144.0)
                    };
                    ScrollArea::vertical()
                        .id_salt("monitor-stack")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.monitors_workspace(ui, height, countdown));
                });
        }
        egui::CentralPanel::default()
            .frame(panel(BACKGROUND, 16))
            .show(ctx, |ui| {
                egui::TopBottomPanel::bottom("resources")
                    .frame(panel(BACKGROUND, 0))
                    .show_inside(ui, |ui| {
                        ui.separator();
                        let is_open = self.drawer.is_some();
                        if icon_button(ui, Icon::Drawer, "Quick Scripture", is_open, true)
                            .on_hover_text("Open offline Scripture lookup (F6)")
                            .clicked()
                        {
                            if is_open {
                                self.drawer = None;
                            } else {
                                self.open_scripture_drawer();
                            }
                        }
                        if is_open {
                            self.scripture_drawer(ui);
                        }
                    });
                if self.library_open {
                    self.library_workspace(ui);
                } else {
                    self.cue_workspace(ui);
                }
            });
    }

    fn show_toolbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("show-controls")
            .frame(panel(BACKGROUND, 8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if primary(
                        ui,
                        "Go Live  F5",
                        self.session.preview.is_some() && !self.session.rehearsal,
                    )
                    .on_hover_text("Publish Preview")
                    .clicked()
                    {
                        self.session.publish();
                    }
                    for (label, key, offset) in
                        [("Previous", "Page Up", -1), ("Next", "Page Down", 1)]
                    {
                        let enabled =
                            self.session.live_neighbor(offset).is_some() && !self.session.rehearsal;
                        if ui
                            .add_enabled(enabled, Button::new(label))
                            .on_hover_text(key)
                            .clicked()
                        {
                            self.session.step_live(offset);
                        }
                    }
                    let live = self.session.live.is_some() || self.session.live_overlay.is_some();
                    if icon_button(
                        ui,
                        Icon::Stop,
                        "Blank",
                        false,
                        live && !self.session.rehearsal,
                    )
                    .on_hover_text("Blank both outputs")
                    .clicked()
                    {
                        self.session.blank();
                    }
                    ui.separator();
                    if ui
                        .selectable_label(self.session.rehearsal, "Rehearsal")
                        .clicked()
                    {
                        self.session.rehearsal = !self.session.rehearsal;
                    }
                    if self.session.live_overlay.is_some()
                        && ui
                            .add_enabled(!self.session.rehearsal, Button::new("Clear overlay"))
                            .clicked()
                    {
                        self.session.clear_overlay();
                    }
                    if icon_button(ui, Icon::Screen, "Monitors", self.show_monitors, true).clicked()
                    {
                        self.show_monitors = !self.show_monitors;
                    }
                    if let Some(playlist) = &self.presentation {
                        let title = &playlist.title;
                        ui.add(Label::new(RichText::new(title).color(MUTED)).truncate())
                            .on_hover_text(title);
                    }
                });
            });
    }

    fn monitors_workspace(&mut self, ui: &mut Ui, height: f32, countdown: Option<u32>) {
        ui.horizontal(|ui| {
            glyph(ui, Icon::Preview, 16.0, ACCENT);
            ui.label(
                RichText::new("Preview")
                    .font(theme::semibold(14.0))
                    .color(ACCENT),
            );
            if let Some(cue) = &self.session.preview {
                let title = self
                    .editable_item()
                    .map(|(item, _, index)| item.slide_label(index))
                    .unwrap_or_else(|| cue.label.as_str().into());
                ui.add(Label::new(RichText::new(title.as_ref()).small().color(MUTED)).truncate())
                    .on_hover_text(title.as_ref());
            }
        });
        let height = height.min(ui.available_width() * 9.0 / 16.0);
        cue_surface(
            ui,
            self.session.preview.as_ref(),
            &mut self.preview_image,
            height,
        );
        ui.horizontal(|ui| {
            glyph(ui, Icon::Play, 16.0, MUTED);
            ui.label(RichText::new("Up next").font(theme::medium(12.0)));
            if let Some(next) = self.session.live_neighbor(1) {
                let title = if next.item_title == next.slide_label {
                    next.item_title.clone()
                } else {
                    format!("{} · {}", next.item_title, next.slide_label)
                };
                ui.add(Label::new(RichText::new(&title).small().color(MUTED)).truncate())
                    .on_hover_text(title);
            } else {
                secondary(
                    ui,
                    if self.session.live_position().is_some() {
                        "End of playlist"
                    } else {
                        "—"
                    },
                );
            }
        });
        ui.separator();
        ui.label(RichText::new("Outputs").font(theme::semibold(14.0)));
        let display_open = self.outputs.projector_showing();
        let display_status = if self.outputs.projector_media_error() {
            ("Media fault", ATTENTION)
        } else if display_open
            && (self.session.live.is_some() || self.session.live_overlay.is_some())
        {
            ("Live", ACTIVE)
        } else if self.outputs.projector_open() && !display_open {
            ("Opening", MUTED)
        } else if self.room.projector_monitor.is_none() {
            ("No display", MUTED)
        } else if !display_open && self.outputs.projector_status() != "Projector closed" {
            ("Unavailable", ATTENTION)
        } else {
            ("Idle", MUTED)
        };
        output_heading(
            ui,
            Icon::Screen,
            "Physical Display",
            display_status,
            self.outputs.projector_status(),
        );
        output_surface(
            ui,
            height,
            false,
            self.room.projector_layout,
            self.session.live.as_ref().filter(|_| display_open),
            self.session.live_overlay.as_ref().filter(|_| display_open),
            &mut self.live_image,
            countdown,
        );
        if let Some(cue) = self.session.live.as_ref().filter(|_| display_open)
            && matches!(cue.content, Content::Video { .. })
        {
            secondary(
                ui,
                if self.outputs.projector_media_error() {
                    "Video fault"
                } else {
                    "Native video · file shown"
                },
            );
        }

        let browser_ready = self.outputs.obs_url().is_some();
        let browser_visible = browser_ready && !self.session.obs_clear;
        let browser_cue = self.session.live.as_ref().filter(|cue| {
            browser_visible
                && match cue.content {
                    Content::Image { .. } | Content::Video { .. } => {
                        self.room.obs_layout == Layout::Fullscreen
                    }
                    Content::Text { .. } | Content::Countdown { .. } => true,
                    Content::Blank | Content::Overlay { .. } => false,
                }
        });
        let browser_overlay = self
            .session
            .live_overlay
            .as_ref()
            .filter(|_| browser_visible);
        let browser_status = if !browser_ready {
            ("Unavailable", ATTENTION)
        } else if self.session.obs_clear {
            ("Cleared", ATTENTION)
        } else if browser_cue.is_some() || browser_overlay.is_some() {
            ("Live", ACTIVE)
        } else {
            ("Idle", MUTED)
        };
        output_heading(
            ui,
            Icon::Broadcast,
            "Browser Output",
            browser_status,
            self.outputs.obs_status(),
        );
        output_surface(
            ui,
            height,
            true,
            self.room.obs_layout,
            browser_cue,
            browser_overlay,
            &mut self.live_image,
            countdown,
        );
        let browser_video =
            browser_cue.is_some_and(|cue| matches!(cue.content, Content::Video { .. }));
        ui.horizontal_wrapped(|ui| {
            let action = if self.session.obs_clear {
                "Restore"
            } else {
                "Clear"
            };
            if ui
                .add_enabled(
                    browser_ready && !self.session.rehearsal,
                    Button::new(action),
                )
                .on_hover_text(format!("{action} Browser Output only"))
                .clicked()
            {
                if self.session.obs_clear {
                    self.session.restore_obs();
                } else {
                    self.session.clear_obs();
                }
            }
            let note = if browser_video {
                "Muted video · file shown"
            } else {
                "Local preview"
            };
            ui.add(Label::new(RichText::new(note).small().color(MUTED)).truncate())
                .on_hover_text("Shows what ShowSure sends. OBS controls the program mix.");
        });
    }

    pub(super) fn edit_workspace(&mut self, ctx: &Context) {
        self.playlist_rail(ctx);
        let width = (ctx.content_rect().width() * 0.21).clamp(190.0, 266.0);
        egui::SidePanel::right("edit-inspector")
            .resizable(false)
            .exact_width(width)
            .frame(panel(PANEL, 12))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.inspector(ui));
            });
        egui::CentralPanel::default()
            .frame(panel(BACKGROUND, 16))
            .show(ctx, |ui| {
                self.edit_canvas(ui);
            });
    }

    fn editable_item(&self) -> Option<(&Item, usize, usize)> {
        let (index, cue) = self.session.selected?;
        Some((self.presentation.as_ref()?.items.get(index)?, index, cue))
    }

    fn edit_canvas(&mut self, ui: &mut Ui) {
        let Some((item, index, selected)) = self.editable_item() else {
            ui.heading("Slide editor");
            secondary(ui, "Select an item in the playlist to edit it.");
            return;
        };
        let title = item.title.clone();
        let cue = item.cues[selected].clone();
        let slide_count = item.cues.len();
        ui.horizontal(|ui| {
            glyph(ui, item_icon(item), 24.0, ACCENT);
            ui.add(Label::new(RichText::new(title).font(theme::semibold(20.0))).truncate());
        });
        ui.horizontal(|ui| {
            secondary(
                ui,
                format!(
                    "{} · Slide {} of {}",
                    item_kind(item),
                    selected + 1,
                    slide_count
                ),
            );
        });
        if slide_count > 1 {
            let mut choice = selected;
            egui::ComboBox::from_id_salt("edit-slide")
                .selected_text((selected + 1).to_string())
                .show_ui(ui, |ui| {
                    for index in 0..slide_count {
                        ui.selectable_value(&mut choice, index, (index + 1).to_string());
                    }
                });
            if choice != selected {
                self.select(index, choice);
            }
        }
        ui.separator();
        self.single_cue_workspace(ui, &cue);
    }

    fn inspector(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            glyph(ui, Icon::Inspector, 20.0, MUTED);
            ui.label(RichText::new("Properties").font(theme::semibold(15.0)));
        });
        ui.separator();
        let Some((item, index, selected)) = self.editable_item() else {
            secondary(ui, "No slide selected");
            return;
        };
        let cue = item.cues[selected].clone();
        ui.label(RichText::new(item.slide_label(selected).as_ref()).font(theme::semibold(14.0)));
        secondary(ui, item_kind(item));
        if item.original.is_some() {
            secondary(ui, count_slides(item));
            if icon_button(ui, Icon::Edit, "Edit lyrics", false, true).clicked() {
                self.dialog = Some(Dialog::Song(SongEditor::edit(index, item)));
            }
            secondary(ui, "Edits apply to this playlist item.");
            return;
        }
        match cue.content {
            Content::Countdown { mut seconds } => {
                ui.label("Duration");
                let duration = ui.add(
                    egui::DragValue::new(&mut seconds)
                        .range(1..=86_400)
                        .suffix(" s")
                        .update_while_editing(false),
                );
                if duration.changed() {
                    self.edit_countdown(seconds);
                }
                ui.horizontal_wrapped(|ui| {
                    for (label, value) in
                        [("15 s", 15), ("30 s", 30), ("1 min", 60), ("5 min", 300)]
                    {
                        if ui.selectable_label(seconds == value, label).clicked() {
                            self.edit_countdown(value);
                        }
                    }
                });
            }
            Content::Image { path } | Content::Video { path } => {
                if let Some(file) = path.file_name() {
                    secondary(ui, file.to_string_lossy());
                }
                if ui.button("Replace file").clicked() {
                    self.replace_media();
                }
            }
            Content::Text {
                text,
                reference: None,
            } => {
                if icon_button(ui, Icon::Edit, "Edit text", false, true).clicked() {
                    self.dialog = Some(Dialog::CueText(CueTextEditor::new(
                        index, selected, text, None,
                    )));
                }
            }
            Content::Overlay { text, subtitle } => {
                if icon_button(ui, Icon::Edit, "Edit overlay", false, true).clicked() {
                    self.dialog = Some(Dialog::CueText(CueTextEditor::new(
                        index,
                        selected,
                        text,
                        Some(subtitle),
                    )));
                }
            }
            Content::Text {
                reference: Some(reference),
                ..
            } => {
                secondary(ui, reference);
            }
            Content::Blank => {}
        }
    }

    pub(super) fn countdown_remaining(&mut self, ctx: &Context) -> Option<u32> {
        if self.live_revision != self.session.revision {
            self.live_revision = self.session.revision;
            self.live_since = Instant::now();
        }
        let Content::Countdown { seconds } = self.session.live.as_ref()?.content else {
            return None;
        };
        let elapsed = self.live_since.elapsed();
        let elapsed_seconds = elapsed.as_secs().min(u64::from(seconds)) as u32;
        if elapsed_seconds < seconds {
            let subsecond = Duration::from_nanos(u64::from(elapsed.subsec_nanos()));
            ctx.request_repaint_after(Duration::from_secs(1) - subsecond);
        }
        Some(seconds - elapsed_seconds)
    }
}

fn output_heading(ui: &mut Ui, icon: Icon, title: &str, status: (&str, Color32), detail: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        glyph(ui, icon, 16.0, MUTED);
        ui.label(RichText::new(title).font(theme::medium(12.0)));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(status.0).small().color(status.1)).truncate());
        });
    })
    .response
    .on_hover_text(detail);
}

#[allow(clippy::too_many_arguments)]
fn output_surface(
    ui: &mut Ui,
    height: f32,
    browser: bool,
    layout: Layout,
    cue: Option<&Cue>,
    overlay: Option<&Cue>,
    image: &mut super::CueImage,
    countdown: Option<u32>,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, INSET);
    if browser {
        paint_checkerboard(&painter, rect);
    }
    let mut frame = rect;
    if overlay.is_some() {
        frame.max.y -= height * 0.24;
    }
    match cue.map(|cue| &cue.content) {
        Some(Content::Text { text, reference }) => {
            crate::outputs::paint_slide(&painter, frame, layout, text, reference.as_deref())
        }
        Some(Content::Countdown { seconds }) => {
            let remaining = countdown.unwrap_or(*seconds);
            crate::outputs::paint_slide(
                &painter,
                frame,
                layout,
                &format!("{}:{:02}", remaining / 60, remaining % 60),
                None,
            );
        }
        Some(Content::Image { .. }) => {
            if let Some(texture) = image.for_cue(ui.ctx(), cue) {
                let size = texture.size_vec2();
                let scale = (frame.width() / size.x).min(frame.height() / size.y);
                painter.image(
                    texture.id(),
                    Rect::from_center_size(frame.center(), size * scale),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        Some(Content::Video { path }) => {
            let title = path.file_name().map(|name| name.to_string_lossy());
            paint_cue_text(
                ui,
                frame,
                title.as_deref().unwrap_or("MP4 video").to_owned(),
                None,
                true,
            );
        }
        _ => {}
    }
    if let Some(Content::Overlay { text, subtitle }) = overlay.map(|cue| &cue.content) {
        let area = Rect::from_min_max(frame.left_bottom(), rect.max);
        crate::outputs::paint_overlay(&painter, area, text, subtitle);
    }
}

pub(super) fn service_row(
    ui: &mut Ui,
    index: usize,
    item: &Item,
    staged: bool,
    live: bool,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, staged, &item.title)
    });
    let painter = ui.painter_at(rect);
    let hover = ui.style().interact(&response);
    let color = if staged {
        SELECTED
    } else if response.hovered() {
        hover.weak_bg_fill
    } else {
        PANEL
    };
    painter.rect_filled(rect, 8, color);
    focus_outline(ui, &response);
    if staged || live || response.has_focus() {
        let bar = Rect::from_min_size(
            rect.min + Vec2::new(2.0, 8.0),
            Vec2::new(3.0, rect.height() - 16.0),
        );
        painter.rect_filled(bar, 2, if live { ACTIVE } else { ACCENT });
    }
    painter.text(
        rect.min + Vec2::new(8.0, 6.0),
        Align2::LEFT_TOP,
        (index + 1).to_string(),
        FontId::proportional(11.0),
        MUTED,
    );
    paint_icon(
        &painter,
        Rect::from_min_size(rect.min + Vec2::new(25.0, 12.0), Vec2::splat(16.0)),
        item_icon(item),
        if staged { ACCENT } else { MUTED },
    );
    let left = rect.left() + 46.0;
    let width = rect.right() - left - 7.0;
    let title = Rect::from_min_size(Pos2::new(left, rect.top() + 6.0), Vec2::new(width, 20.0));
    paint_lines(ui, title, &item.title, 13.0, TEXT, 1);
    let status = if live {
        "Live".to_owned()
    } else {
        count_slides(item)
    };
    let detail = format!("{}  ·  {status}", item_kind(item));
    let line = Rect::from_min_size(Pos2::new(left, rect.top() + 24.0), Vec2::new(width, 17.0));
    paint_lines(
        ui,
        line,
        &detail,
        11.5,
        if live { ACTIVE } else { MUTED },
        1,
    );
    response.on_hover_text(&item.title)
}

struct SlideTile<'a> {
    size: Vec2,
    index: usize,
    label: &'a str,
    cue: &'a Cue,
    selected: bool,
    live: bool,
    layout: SlideLayout,
}

fn cue_tile(ui: &mut Ui, tile: SlideTile<'_>, images: &mut CueImage) -> Response {
    let (rect, response) = ui.allocate_exact_size(tile.size, Sense::click());
    let number = (tile.index + 1).to_string();
    let name = if tile.label == number {
        format!("Slide {number}")
    } else {
        format!("Slide {number}, {}", tile.label)
    };
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, tile.selected, &name)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter_at(rect);
    let fill = if tile.selected {
        SELECTED
    } else if response.hovered() {
        ELEVATED
    } else {
        INSET
    };
    let border = if tile.selected || response.has_focus() {
        ACCENT
    } else if tile.live {
        ACTIVE
    } else {
        DIVIDER
    };
    painter.rect_filled(rect, 8, fill);

    let mut header = rect.shrink2(Vec2::new(9.0, 5.0));
    header.max.y = header.min.y + 20.0;
    painter.text(
        header.left_top(),
        Align2::LEFT_TOP,
        &number,
        theme::medium(12.0),
        if tile.selected { ACCENT } else { MUTED },
    );
    let status = match (tile.live, tile.selected) {
        (true, true) => "LIVE · SELECTED",
        (true, false) => "LIVE",
        (false, true) => "SELECTED",
        (false, false) => "",
    };
    painter.text(
        header.right_top(),
        Align2::RIGHT_TOP,
        status,
        theme::medium(9.0),
        if tile.live { ACTIVE } else { ACCENT },
    );

    let mut body = rect.shrink(4.0);
    body.min.y += 21.0;
    let excerpt = match &tile.cue.content {
        Content::Text { text, .. } | Content::Overlay { text, .. } => text.as_str(),
        _ => cue_excerpt(tile.cue),
    };
    if tile.layout == SlideLayout::List
        && matches!(
            tile.cue.content,
            Content::Text { .. } | Content::Overlay { .. }
        )
    {
        paint_slide_backdrop(ui, body, tile.cue, images);
        let text = body.shrink2(Vec2::new(8.0, 5.0));
        let font = (body.height() * 0.24).clamp(12.0, 18.0);
        let rows = (text.height() / (font * 1.25)).floor().max(1.0) as usize;
        paint_lines(ui, text, excerpt, font, TEXT, rows);
    } else {
        let ratio = tile.cue.canvas.width as f32 / tile.cue.canvas.height as f32;
        let width = body.width().min(body.height() * ratio);
        let artwork = Rect::from_center_size(body.center(), Vec2::new(width, width / ratio));
        paint_slide_preview(ui, artwork, tile.cue, images);
    }

    painter.rect_stroke(
        rect,
        8,
        Stroke::new(if tile.selected { 1.5_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    focus_outline(ui, &response);
    response.on_hover_text(if excerpt.is_empty() {
        name
    } else {
        format!("{name}\n{excerpt}")
    })
}

fn paint_lines(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32, max_rows: usize) {
    let painter = ui.painter_at(rect);
    let mut job = LayoutJob::simple(
        text.to_owned(),
        FontId::proportional(size),
        color,
        rect.width(),
    );
    job.wrap.max_rows = max_rows;
    let galley = painter.layout_job(job);
    painter.galley(rect.min, galley, color);
}

pub(super) fn item_kind(item: &Item) -> &'static str {
    if item.original.is_some() {
        return "Song";
    }
    match item.cues.first().map(|cue| &cue.content) {
        Some(Content::Text {
            reference: Some(_), ..
        }) => "Scripture",
        Some(Content::Image { .. }) => "Image",
        Some(Content::Video { .. }) => "Video",
        Some(Content::Countdown { .. }) => "Countdown",
        Some(Content::Overlay { .. }) => "Overlay",
        Some(Content::Blank) => "Blank",
        _ => "Slide",
    }
}

pub(super) fn item_icon(item: &Item) -> Icon {
    match item_kind(item) {
        "Song" => Icon::Song,
        "Scripture" => Icon::Scripture,
        "Countdown" => Icon::Timer,
        "Image" | "Video" => Icon::Media,
        _ => Icon::Slide,
    }
}

fn count_slides(item: &Item) -> String {
    let count = item.cues.len();
    if count == 1 {
        "1 slide".to_owned()
    } else {
        format!("{count} slides")
    }
}
