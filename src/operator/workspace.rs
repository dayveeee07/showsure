use std::collections::HashMap;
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
use super::{CueSurfaceSize, Operator, cue_excerpt, cue_surface, paint_cue_text};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum CueDensity {
    #[default]
    Standard,
    Compact,
}

impl CueDensity {
    fn columns(self, available: f32, gap: f32) -> usize {
        let (target, limit) = match self {
            Self::Standard => (174.0, 4),
            Self::Compact => (140.0, 6),
        };
        (((available + gap) / (target + gap)).floor() as usize).clamp(1, limit)
    }

    fn tile_height(self, width: f32) -> f32 {
        match self {
            Self::Standard => (width * 0.58).clamp(112.0, 258.0),
            Self::Compact => (width * 0.52).clamp(88.0, 170.0),
        }
    }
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
        ui.horizontal(|ui| {
            secondary(ui, format!("{} · {}", item_kind(item), count_slides(item)));
            if item.cues.len() > 1 {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.selectable_value(&mut self.cue_density, CueDensity::Compact, "Compact");
                    ui.selectable_value(&mut self.cue_density, CueDensity::Standard, "Standard");
                });
            } else {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(if live_cue == Some(0) {
                            "Published + selected"
                        } else {
                            "Selected"
                        })
                        .font(theme::medium(12.0))
                        .color(if live_cue == Some(0) {
                            ACTIVE
                        } else {
                            ACCENT
                        }),
                    );
                });
            }
        });
        ui.add_space(8.0);
        if item.cues.len() == 1 {
            let cue = item.cues[0].clone();
            self.single_cue_workspace(ui, &cue);
            return;
        }

        let gap = ui.spacing().item_spacing.x;
        let available = ui.available_width();
        let columns = self.cue_density.columns(available, gap);
        let width = ((available - gap * (columns - 1) as f32) / columns as f32).floor();
        let tile_height = self.cue_density.tile_height(width);
        let focus_key = ui.id().with("cue-focus");
        let selection = (key, selected);
        let reveal = ui.data_mut(|data| {
            let previous = data.get_temp::<(Id, usize)>(focus_key);
            data.insert_temp(focus_key, selection);
            previous != Some(selection)
        });
        let labels: Vec<_> = (0..item.cues.len())
            .map(|index| item.slide_label(index))
            .collect();
        let mut label_counts = HashMap::new();
        for label in &labels {
            *label_counts.entry(label.as_ref()).or_insert(0) += 1;
        }
        let mut occurrences = HashMap::new();
        let mut chosen = None;
        ScrollArea::vertical()
            .id_salt(key)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row, cues) in item.cues.chunks(columns).enumerate() {
                    ui.horizontal(|ui| {
                        for (column, cue) in cues.iter().enumerate() {
                            let index = row * columns + column;
                            let label = labels[index].as_ref();
                            let count = label_counts[label];
                            let title = if count > 1 {
                                let occurrence = occurrences.entry(label).or_insert(0);
                                *occurrence += 1;
                                format!("{label} · {occurrence}/{count}")
                            } else {
                                label.to_owned()
                            };
                            let response = cue_tile(
                                ui,
                                Vec2::new(width, tile_height),
                                index,
                                &title,
                                cue,
                                index == selected,
                                live_cue == Some(index),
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
        let width = available.min((ui.available_height() * 16.0 / 9.0).max(180.0));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space((available - width) * 0.5);
            ui.vertical(|ui| {
                ui.set_width(width);
                cue_surface(
                    ui,
                    Some(cue),
                    None,
                    &mut self.preview_image,
                    CueSurfaceSize {
                        height: width * 9.0 / 16.0,
                        countdown: None,
                    },
                    "",
                );
            });
        });
    }

    pub(super) fn show_workspace(&mut self, ctx: &Context, countdown: Option<u32>) {
        self.show_toolbar(ctx);
        self.playlist_rail(ctx, true);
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
                self.cue_workspace(ui);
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
            None,
            &mut self.preview_image,
            CueSurfaceSize {
                height,
                countdown: None,
            },
            "Select a slide",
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
        self.playlist_rail(ctx, false);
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
        let labels: Vec<_> = (0..item.cues.len())
            .map(|index| numbered_slide_title(index, &item.slide_label(index)))
            .collect();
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
                    labels.len()
                ),
            );
        });
        if labels.len() > 1 {
            let mut choice = selected;
            egui::ComboBox::from_id_salt("edit-slide")
                .selected_text(&labels[selected])
                .show_ui(ui, |ui| {
                    for (index, label) in labels.iter().enumerate() {
                        ui.selectable_value(&mut choice, index, label);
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
        let cell = 12.0;
        for row in 0..(rect.height() / cell).ceil() as usize {
            for col in (row % 2..(rect.width() / cell).ceil() as usize).step_by(2) {
                let min = rect.min + Vec2::new(col as f32, row as f32) * cell;
                painter.rect_filled(
                    Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect),
                    0.0,
                    PANEL,
                );
            }
        }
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

fn cue_tile(
    ui: &mut Ui,
    size: Vec2,
    index: usize,
    title: &str,
    cue: &Cue,
    staged: bool,
    live: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let text = match &cue.content {
        Content::Text { text, .. } | Content::Overlay { text, .. } => text.as_str(),
        _ => cue_excerpt(cue),
    };
    let label = numbered_slide_title(index, title);
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, staged, &label));
    let painter = ui.painter_at(rect);
    let fill = if staged {
        SELECTED
    } else if response.hovered() {
        ELEVATED
    } else {
        INSET
    };
    let border = if staged || response.has_focus() {
        ACCENT
    } else if live {
        ACTIVE
    } else {
        DIVIDER
    };
    painter.rect(
        rect,
        8,
        fill,
        Stroke::new(if staged { 1.5_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    focus_outline(ui, &response);
    let padded = rect.shrink2(Vec2::new(10.0, 8.0));
    let mut heading = padded;
    heading.max.y = heading.min.y + 19.0;
    if live || staged {
        let state = match (live, staged) {
            (true, true) => "LIVE · SELECTED",
            (true, false) => "LIVE",
            _ => "SELECTED",
        };
        let font = theme::medium(9.0);
        let color = if live { ACTIVE } else { ACCENT };
        let marker = painter.layout_no_wrap(state.to_owned(), font, color);
        let width = marker.size().x;
        painter.galley(heading.right_top() - Vec2::new(width, -2.0), marker, color);
        heading.max.x -= width + 6.0;
    }
    let section_color = MUTED;
    paint_lines(
        ui,
        heading,
        &label,
        13.0,
        if staged { ACCENT } else { section_color },
        1,
    );
    let mut body = padded;
    body.min.y += 20.0;
    let body = body.shrink2(Vec2::new(4.0, 4.0));
    let painter = ui.painter_at(body);
    let size = (body.width() * 0.08).clamp(11.0, 22.0);
    let layout = |size: f32, max_rows| {
        let mut job = LayoutJob::simple(
            text.to_owned(),
            FontId::proportional(size),
            TEXT,
            body.width(),
        );
        job.halign = Align::Center;
        job.wrap.max_rows = max_rows;
        painter.layout_job(job)
    };
    let galley = [size, size * 0.85, 11.0]
        .into_iter()
        .map(|size| layout(size, usize::MAX))
        .find(|galley| galley.size().y <= body.height())
        .unwrap_or_else(|| {
            let height = ui.fonts_mut(|fonts| fonts.row_height(&FontId::proportional(11.0)));
            layout(11.0, (body.height() / height).floor().max(1.0) as usize)
        });
    painter.galley(body.center() - galley.rect.center().to_vec2(), galley, TEXT);
    response.on_hover_text(text)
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

fn item_icon(item: &Item) -> Icon {
    match item_kind(item) {
        "Song" => Icon::Song,
        "Scripture" => Icon::Scripture,
        "Countdown" => Icon::Timer,
        "Image" | "Video" => Icon::Media,
        _ => Icon::Slide,
    }
}

fn numbered_slide_title(index: usize, title: &str) -> String {
    let number = index + 1;
    if title == format!("Slide {number}") {
        title.to_owned()
    } else {
        format!("{number}   {title}")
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
