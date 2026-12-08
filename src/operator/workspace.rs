use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Button, Color32, Context, FontId, Id, Pos2, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType, text::LayoutJob,
};

use crate::core::{Content, Cue, Item};

use super::theme::{
    self, ACCENT, ACTIVE, ATTENTION, DIVIDER, INSET, Icon, MUTED, PANEL, RAIL, TEXT, card, glyph,
    paint_icon, primary, rail, secondary,
};
use super::{CueCardSize, Operator, cue_card, cue_excerpt, cue_surface, paint_cue_text};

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
            ui.heading("Cues");
            secondary(ui, "Add or select an item in the service order.");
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

        card(PANEL, DIVIDER, 13).show(ui, |ui| {
            ui.set_width((ui.available_width() - 2.0).max(100.0));
            ui.horizontal(|ui| {
                glyph(ui, item_icon(item), 21.0, ACCENT);
                ui.add(egui::Label::new(RichText::new(&item.title).size(24.0).strong()).truncate())
                    .on_hover_text(&item.title);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(item_kind(item)).color(ACCENT));
                secondary(ui, count_cues(item));
                if item.cues.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.selectable_value(&mut self.cue_density, CueDensity::Compact, "Compact");
                        ui.selectable_value(
                            &mut self.cue_density,
                            CueDensity::Standard,
                            "Standard",
                        );
                    });
                }
            });
        });
        ui.add_space(4.0);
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
        let mut label_counts = HashMap::new();
        for cue in &item.cues {
            *label_counts.entry(cue.label.as_str()).or_insert(0) += 1;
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
                            let label = cue.label.as_str();
                            let count = label_counts[label];
                            let title = if count > 1 {
                                let occurrence = occurrences.entry(label).or_insert(0);
                                *occurrence += 1;
                                format!("{label} · {occurrence}/{count}")
                            } else {
                                cue.label.clone()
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
        let canvas_width = ui.available_width().min(1260.0);
        let max_height = (ui.available_height() - 85.0).max(128.0);
        let height = (canvas_width * 0.55).min(max_height).clamp(128.0, 610.0);
        ScrollArea::vertical()
            .id_salt("single-cue")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let inset = ((ui.available_width() - canvas_width) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space((inset - ui.spacing().item_spacing.x).max(0.0));
                    card(PANEL, DIVIDER, 12).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((canvas_width - 26.0).max(100.0));
                            cue_surface(
                                ui,
                                Some(cue),
                                None,
                                &mut self.preview_image,
                                CueCardSize {
                                    height,
                                    countdown: None,
                                    detail: None,
                                },
                                "",
                            );
                            match &cue.content {
                                Content::Countdown { seconds } => {
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Duration");
                                        let mut duration = *seconds;
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut duration)
                                                    .range(1..=86_400)
                                                    .suffix(" s")
                                                    .update_while_editing(false),
                                            )
                                            .changed()
                                        {
                                            self.edit_countdown(duration);
                                        }
                                        for (label, value) in [
                                            ("15 s", 15),
                                            ("30 s", 30),
                                            ("1 min", 60),
                                            ("5 min", 300),
                                        ] {
                                            if ui
                                                .selectable_label(*seconds == value, label)
                                                .clicked()
                                            {
                                                self.edit_countdown(value);
                                            }
                                        }
                                    });
                                }
                                Content::Image { path } | Content::Video { path } => {
                                    ui.horizontal_wrapped(|ui| {
                                        glyph(ui, Icon::Media, 16.0, MUTED);
                                        if let Some(file) = path.file_name() {
                                            secondary(ui, file.to_string_lossy().as_ref());
                                        }
                                        if ui.button("Replace file").clicked() {
                                            self.replace_media();
                                        }
                                    });
                                }
                                _ => {}
                            }
                        });
                    });
                });
            });
    }

    pub(super) fn monitor_rail(&mut self, ctx: &Context) {
        let width = (ctx.content_rect().width() * 0.24).clamp(246.0, 428.0);
        egui::SidePanel::right("cue-monitors")
            .resizable(false)
            .exact_width(width)
            .frame(rail().outer_margin(egui::Margin::symmetric(6, 3)))
            .show(ctx, |ui| {
                let vertical_limit = ((ui.available_height() - 371.0) * 0.5).max(68.0);
                let aspect_height = ((ui.available_width() - 24.0) * 9.0 / 16.0).min(216.0);
                let height = vertical_limit.min(aspect_height);
                ScrollArea::vertical()
                    .id_salt("monitor-stack")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.monitors_workspace(ui, height));
            });
    }

    fn monitors_workspace(&mut self, ui: &mut Ui, height: f32) {
        let live_time = self.countdown_remaining(ui.ctx());
        let playing = self.session.live.is_some() || self.session.live_overlay.is_some();
        let live_detail = self
            .session
            .live_item_title()
            .zip(self.session.live.as_ref())
            .map(|(item, cue)| {
                if item == cue.label {
                    item.to_owned()
                } else {
                    format!("{item} · {}", cue.label)
                }
            });
        cue_card(
            ui,
            "Live",
            if playing { ACTIVE } else { MUTED },
            self.session.live.as_ref(),
            self.session.live_overlay.as_ref(),
            &mut self.live_image,
            CueCardSize {
                height,
                countdown: live_time,
                detail: live_detail.as_deref(),
            },
        );
        self.destination_status(ui);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.session.live_neighbor(-1).is_some() && !self.session.rehearsal,
                    Button::new("Previous Live"),
                )
                .on_hover_text("Page Up")
                .clicked()
            {
                self.session.step_live(-1);
            }
            if ui
                .add_enabled(
                    self.session.live_neighbor(1).is_some() && !self.session.rehearsal,
                    Button::new("Next Live"),
                )
                .on_hover_text("Page Down")
                .clicked()
            {
                self.session.step_live(1);
            }
            if let Some((position, length)) = self.session.live_position() {
                secondary(ui, format!("{position} / {length}"));
            }
        });
        ui.add_space(4.0);
        let label = if self.session.rehearsal {
            "Preview · Rehearsal"
        } else {
            "Preview"
        };
        cue_card(
            ui,
            label,
            ACCENT,
            self.session.preview.as_ref(),
            None,
            &mut self.preview_image,
            CueCardSize {
                height,
                countdown: None,
                detail: None,
            },
        );
        let publish = ui
            .with_layout(
                egui::Layout::top_down_justified(egui::Align::Center),
                |ui| {
                    primary(
                        ui,
                        "Go Live  F5",
                        self.session.preview.is_some() && !self.session.rehearsal,
                    )
                    .on_hover_text("Send Preview to the live outputs")
                    .clicked()
                },
            )
            .inner;
        if publish {
            self.session.publish();
        }
        card(PANEL, DIVIDER, 11).show(ui, |ui| {
            ui.set_width((ui.available_width() - 2.0).max(90.0));
            ui.horizontal(|ui| {
                glyph(ui, Icon::Play, 15.0, ACCENT);
                ui.label(RichText::new("Up Next").size(15.0).strong());
            });
            if let Some(next) = self.session.live_neighbor(1) {
                let title = if next.item_title == next.cue.label {
                    next.item_title.clone()
                } else {
                    format!("{} · {}", next.item_title, next.cue.label)
                };
                ui.label(RichText::new(title).strong());
                let excerpt = cue_excerpt(&next.cue);
                if !excerpt.is_empty() && excerpt != next.cue.label {
                    secondary(ui, excerpt);
                }
            } else if self.session.live_position().is_some() {
                secondary(ui, "End of service");
            } else {
                secondary(ui, "Go Live to start the service order.");
            }
        });
    }

    fn destination_status(&self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let projector = self.outputs.projector_open();
            status_pill(
                ui,
                Icon::Screen,
                if projector {
                    "Projector open"
                } else {
                    "Projector closed"
                },
                if projector { ACTIVE } else { MUTED },
                self.outputs.projector_status(),
            );
            let (text, color) = if self.session.obs_clear {
                ("OBS cleared", ATTENTION)
            } else if self.outputs.obs_url().is_some() {
                ("OBS URL ready", ACCENT)
            } else {
                ("OBS unavailable", MUTED)
            };
            status_pill(ui, Icon::Broadcast, text, color, self.outputs.obs_status());
        });
    }

    fn countdown_remaining(&mut self, ctx: &Context) -> Option<u32> {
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

fn status_pill(ui: &mut Ui, icon: Icon, label: &str, color: Color32, detail: &str) {
    theme::panel(PANEL, 5)
        .corner_radius(8)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                glyph(ui, icon, 13.0, color);
                ui.label(RichText::new(label).size(11.5).color(color));
            });
        })
        .response
        .on_hover_text(detail);
}

pub(super) fn service_row(
    ui: &mut Ui,
    index: usize,
    item: &Item,
    staged: bool,
    live: bool,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 51.0), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, staged, &item.title)
    });
    let painter = ui.painter_at(rect);
    let hover = ui.style().interact(&response);
    let color = if staged {
        Color32::from_rgb(29, 49, 77)
    } else if response.hovered() {
        hover.weak_bg_fill
    } else {
        RAIL
    };
    painter.rect_filled(rect, 9, color);
    if staged || live || response.has_focus() {
        let bar = Rect::from_min_size(
            rect.min + Vec2::new(2.0, 8.0),
            Vec2::new(3.0, rect.height() - 16.0),
        );
        painter.rect_filled(bar, 2, if live { ACTIVE } else { ACCENT });
    }
    painter.text(
        rect.min + Vec2::new(10.0, 8.0),
        Align2::LEFT_TOP,
        (index + 1).to_string(),
        FontId::monospace(11.0),
        MUTED,
    );
    paint_icon(
        &painter,
        Rect::from_min_size(rect.min + Vec2::new(29.0, 16.0), Vec2::splat(16.0)),
        item_icon(item),
        if staged { ACCENT } else { MUTED },
    );
    let left = rect.left() + 53.0;
    let width = rect.right() - left - 7.0;
    let title = Rect::from_min_size(Pos2::new(left, rect.top() + 6.0), Vec2::new(width, 20.0));
    paint_lines(ui, title, &item.title, 15.0, TEXT, 1);
    let status = if live {
        "Live".to_owned()
    } else {
        count_cues(item)
    };
    let detail = format!("{}  ·  {status}", item_kind(item));
    let line = Rect::from_min_size(Pos2::new(left, rect.top() + 29.0), Vec2::new(width, 17.0));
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
    let label = format!("Cue {} · {title}", index + 1);
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, staged, &label));
    let painter = ui.painter_at(rect);
    let fill = if staged {
        Color32::from_rgb(20, 35, 57)
    } else if response.hovered() {
        Color32::from_rgb(24, 33, 47)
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
        12,
        fill,
        Stroke::new(if staged { 1.5_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    let padded = rect.shrink2(Vec2::new(10.0, 8.0));
    let mut heading = padded;
    heading.max.y = heading.min.y + 19.0;
    if live {
        painter.text(
            heading.right_top(),
            Align2::RIGHT_TOP,
            "LIVE",
            FontId::proportional(10.5),
            ACTIVE,
        );
        heading.max.x -= 33.0;
    }
    let section_color = if cue.label.starts_with("Chorus") {
        Color32::from_rgb(177, 207, 255)
    } else if cue.label.starts_with("Bridge") {
        Color32::from_rgb(183, 169, 244)
    } else {
        MUTED
    };
    paint_lines(
        ui,
        heading,
        &format!("{}   {title}", index + 1),
        13.0,
        if staged { ACCENT } else { section_color },
        1,
    );
    let mut body = padded;
    body.min.y += 20.0;
    paint_cue_text(ui, body, text.to_owned(), None, true);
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

fn item_kind(item: &Item) -> &'static str {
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

fn count_cues(item: &Item) -> String {
    let count = item.cues.len();
    if count == 1 {
        "1 cue".to_owned()
    } else {
        format!("{count} cues")
    }
}
