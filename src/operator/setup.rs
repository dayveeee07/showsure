use std::net::TcpListener;

use eframe::egui::{
    self, Button, ComboBox, Context, DragValue, Label, RichText, ScrollArea, TextEdit, Ui,
};

use crate::core::Layout;
use crate::outputs;

use super::Operator;
use super::theme::{
    self, ACCENT, ATTENTION, BACKGROUND, DIVIDER, Icon, MUTED, PANEL, card, glyph, panel, primary,
    secondary,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SetupPage {
    Outputs,
    Shortcuts,
    Notices,
}

impl Operator {
    pub(super) fn setup_workspace(&mut self, ctx: &Context) {
        egui::SidePanel::left("setup-pages")
            .exact_width(172.0)
            .resizable(false)
            .frame(panel(PANEL, 12))
            .show(ctx, |ui| {
                ui.label(RichText::new("Setup").font(theme::semibold(15.0)));
                ui.separator();
                ui.selectable_value(&mut self.setup_page, SetupPage::Outputs, "Outputs");
                ui.selectable_value(
                    &mut self.setup_page,
                    SetupPage::Shortcuts,
                    "Keyboard Shortcuts",
                );
                ui.selectable_value(
                    &mut self.setup_page,
                    SetupPage::Notices,
                    "Third-party notices",
                );
                ui.add_space(12.0);
                secondary(ui, "Planned");
                for name in ["Styles", "Defaults", "General", "Appearance"] {
                    ui.add_enabled(false, Button::new(name).frame(false));
                }
            });
        egui::CentralPanel::default()
            .frame(panel(BACKGROUND, 16))
            .show(ctx, |ui| {
                if self.setup_page == SetupPage::Outputs {
                    egui::TopBottomPanel::bottom("apply-output-settings")
                        .frame(panel(BACKGROUND, 0))
                        .show_inside(ui, |ui| self.output_apply_bar(ui));
                }
                ScrollArea::vertical()
                    .id_salt("setup-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(1088.0));
                        match self.setup_page {
                            SetupPage::Outputs => self.output_settings(ui),
                            SetupPage::Notices => {
                                ui.heading("Third-party notices");
                                for (name, license) in [
                                    (
                                        "Inter 4.1 · SIL Open Font License 1.1",
                                        include_str!("../../assets/ui/Inter-OFL.txt"),
                                    ),
                                    (
                                        "Phosphor Regular 2.1.2 · MIT License",
                                        include_str!("../../assets/ui/Phosphor-MIT.txt"),
                                    ),
                                ] {
                                    ui.collapsing(name, |ui| {
                                        ui.add(Label::new(license).selectable(true));
                                    });
                                }
                            }
                            SetupPage::Shortcuts => {
                                ui.heading("Keyboard Shortcuts");
                                egui::Grid::new("keys")
                                    .spacing([24.0, 10.0])
                                    .show(ui, |ui| {
                                        for (key, action) in [
                                            ("F5", "Go Live"),
                                            ("F6", "Open Quick Scripture in Show"),
                                            ("↑ / ↓", "Select previous or next slide in Preview"),
                                            (
                                                "Page Up / Page Down",
                                                "Previous or next published slide",
                                            ),
                                            ("Escape", "Close the Scripture drawer or dialog"),
                                        ] {
                                            ui.label(RichText::new(key).font(theme::medium(13.0)));
                                            secondary(ui, action);
                                            ui.end_row();
                                        }
                                    });
                            }
                        }
                    });
            });
    }

    fn output_settings(&mut self, ui: &mut Ui) {
        ui.heading("Outputs");
        ui.horizontal(|ui| {
            ui.label("Room name");
            ui.add(TextEdit::singleline(&mut self.room_draft.name).desired_width(238.0));
        });
        ui.add_space(8.0);
        if ui.available_width() >= 610.0 {
            ui.columns(2, |columns| {
                self.display_settings(&mut columns[0]);
                self.browser_settings(&mut columns[1]);
            });
        } else {
            self.display_settings(ui);
            self.browser_settings(ui);
        }
    }

    fn output_apply_bar(&mut self, ui: &mut Ui) {
        ui.set_max_width(ui.available_width().min(1088.0));
        ui.separator();
        let display = self.room.projector_monitor != self.room_draft.projector_monitor
            || self.room.projector_layout != self.room_draft.projector_layout;
        let browser = self.room.obs_port != self.room_draft.obs_port
            || self.room.obs_layout != self.room_draft.obs_layout;
        let target = match (display, browser) {
            (true, true) => "Apply to both outputs",
            (true, false) => "Apply to Physical Display",
            (false, true) => "Apply to Browser Output",
            (false, false) => "Save room name",
        };
        let pending = self.room != self.room_draft;
        let ready = pending && !self.room_draft.name.trim().is_empty() && !self.session.rehearsal;
        ui.horizontal_wrapped(|ui| {
            if primary(ui, if pending { target } else { "Apply changes" }, ready).clicked() {
                self.apply_room();
            }
            if ui
                .add_enabled(pending, Button::new("Discard changes"))
                .clicked()
            {
                self.room_draft = self.room.clone();
                self.room_error = None;
            }
            if self.session.rehearsal {
                ui.label(RichText::new("Output changes are paused in rehearsal.").color(ATTENTION));
            } else if pending {
                ui.label(RichText::new("Unapplied changes").color(ATTENTION));
            } else {
                secondary(ui, "Settings applied");
            }
        });
        if let Some(error) = &self.room_error {
            ui.label(RichText::new(error).color(ATTENTION));
        }
        if self.room.projector_monitor != self.room_draft.projector_monitor {
            secondary(
                ui,
                "Changing the selected display closes its output. Open it again after applying.",
            );
        }
        if self.room.obs_port != self.room_draft.obs_port {
            secondary(
                ui,
                "Changing the port stops the Browser Output. Start it again and copy the new URL.",
            );
        }
    }

    fn display_settings(&mut self, ui: &mut Ui) {
        destination_group(
            ui,
            Icon::Screen,
            "Physical Display",
            self.outputs.projector_status().to_owned(),
            |ui| {
                ui.label("Windows display");
                let selected = self.monitors.iter().find(|monitor| {
                    Some(&monitor.id) == self.room_draft.projector_monitor.as_ref()
                });
                let monitor_label = selected
                    .map(|monitor| monitor.label.as_str())
                    .unwrap_or_else(|| {
                        if self.room_draft.projector_monitor.is_some() {
                            "Saved display unavailable"
                        } else {
                            "Choose a display"
                        }
                    });
                ComboBox::from_id_salt("projector-monitor")
                    .selected_text(monitor_label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.room_draft.projector_monitor,
                            None,
                            "No display",
                        );
                        for monitor in &self.monitors {
                            ui.selectable_value(
                                &mut self.room_draft.projector_monitor,
                                Some(monitor.id.clone()),
                                &monitor.label,
                            );
                        }
                    });
                layout(ui, "display-layout", &mut self.room_draft.projector_layout);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let open = self.outputs.projector_open();
                    let ready = !self.session.rehearsal
                        && (open
                            || (self.room.projector_monitor == self.room_draft.projector_monitor
                                && selected_is_available(&self.monitors, &self.room)));
                    if ui
                        .add_enabled(
                            ready,
                            Button::new(if open {
                                "Close Display"
                            } else {
                                "Open Display"
                            }),
                        )
                        .clicked()
                    {
                        self.outputs.set_projector_open(!open);
                    }
                    if ui.button("Refresh displays").clicked() {
                        self.monitors = outputs::monitors();
                    }
                    if ui
                        .button("Identify in Windows")
                        .on_hover_text("Open Windows Display settings and choose Identify")
                        .clicked()
                    {
                        identify_displays(&mut self.room_error);
                    }
                });
            },
        );
    }

    fn browser_settings(&mut self, ui: &mut Ui) {
        destination_group(
            ui,
            Icon::Broadcast,
            "Browser Output",
            self.outputs.obs_status().to_owned(),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Loopback port");
                    ui.add(
                        DragValue::new(&mut self.room_draft.obs_port)
                            .range(1..=65535)
                            .update_while_editing(false),
                    );
                });
                layout(ui, "browser-layout", &mut self.room_draft.obs_layout);
                ui.add_space(4.0);
                if let Some(url) = self.outputs.obs_url() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(Label::new(RichText::new(&url).color(MUTED)).selectable(true));
                        if ui.button("Copy URL").clicked() {
                            ui.ctx().copy_text(url);
                        }
                    });
                } else if ui
                    .add_enabled(
                        !self.session.rehearsal && self.room.obs_port == self.room_draft.obs_port,
                        Button::new("Start Browser"),
                    )
                    .clicked()
                {
                    self.outputs.start_browser(self.room.obs_port);
                }
            },
        );
    }

    pub(super) fn apply_room(&mut self) {
        if self.session.rehearsal
            || self.room == self.room_draft
            || self.room_draft.name.trim().is_empty()
        {
            return;
        }
        let Some(store) = &self.store else {
            self.room_error = Some("Local storage is unavailable.".to_owned());
            return;
        };
        let candidate = self.room_draft.clone();
        // Reserve the new port before saving. A conflict leaves the current endpoint serving Live.
        let listener = if self.room.obs_port != candidate.obs_port {
            match TcpListener::bind(("127.0.0.1", candidate.obs_port)) {
                Ok(listener) => Some(listener),
                Err(error) => {
                    self.room_error = Some(format!(
                        "Browser port {} is unavailable. {error}",
                        candidate.obs_port
                    ));
                    return;
                }
            }
        } else {
            None
        };
        if let Err(error) = store.save_room(&candidate) {
            self.room_error = Some(format!("Could not save output settings. {error}"));
            return;
        }
        if self.room.projector_monitor != candidate.projector_monitor {
            self.outputs.set_projector_open(false);
        }
        if let Some(listener) = listener {
            self.outputs.disarm_browser(candidate.obs_port, listener);
        }
        self.room = candidate;
        self.room_error = None;
    }
}

fn selected_is_available(monitors: &[outputs::Monitor], room: &crate::core::Room) -> bool {
    monitors
        .iter()
        .any(|monitor| Some(&monitor.id) == room.projector_monitor.as_ref())
}

fn identify_displays(error: &mut Option<String>) {
    if let Err(failure) = std::process::Command::new("explorer.exe")
        .arg("ms-settings:display")
        .spawn()
    {
        *error = Some(format!(
            "Could not open Windows Display settings. {failure}"
        ));
    }
}

fn destination_group(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    status: String,
    body: impl FnOnce(&mut Ui),
) {
    let width = ui.available_width();
    card(PANEL, DIVIDER, 12).show(ui, |ui| {
        ui.set_width(width - 26.0);
        ui.horizontal(|ui| {
            glyph(ui, icon, 20.0, ACCENT);
            ui.label(RichText::new(name).font(theme::semibold(16.0)));
        });
        secondary(ui, status);
        ui.separator();
        body(ui);
    });
}

fn layout(ui: &mut Ui, id: &str, layout: &mut Layout) {
    ui.horizontal(|ui| {
        ui.label("Layout");
        ComboBox::from_id_salt(id)
            .selected_text(layout_name(*layout))
            .show_ui(ui, |ui| {
                for value in [Layout::Fullscreen, Layout::LowerThird] {
                    ui.selectable_value(layout, value, layout_name(value));
                }
            });
    });
}

pub(super) fn layout_name(layout: Layout) -> &'static str {
    match layout {
        Layout::Fullscreen => "Full screen",
        Layout::LowerThird => "Lower third",
    }
}
