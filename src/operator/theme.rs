use std::sync::Arc;

use eframe::egui::{
    self, Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Painter, Rect,
    RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, WidgetType,
};

pub(super) const BACKGROUND: Color32 = Color32::from_rgb(18, 19, 22);
pub(super) const PANEL: Color32 = Color32::from_rgb(27, 29, 33);
pub(super) const ELEVATED: Color32 = Color32::from_rgb(38, 40, 46);
pub(super) const DIVIDER: Color32 = Color32::from_rgb(52, 55, 63);
pub(super) const INSET: Color32 = Color32::from_rgb(12, 13, 16);
pub(super) const TEXT: Color32 = Color32::from_rgb(244, 244, 245);
pub(super) const MUTED: Color32 = Color32::from_rgb(161, 161, 170);
pub(super) const ACCENT: Color32 = Color32::from_rgb(82, 139, 255);
pub(super) const SELECTED: Color32 = Color32::from_rgb(33, 49, 78);
pub(super) const ACTIVE: Color32 = Color32::from_rgb(126, 220, 171);
pub(super) const ATTENTION: Color32 = Color32::from_rgb(255, 197, 115);

fn family(name: &'static str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub(super) fn medium(size: f32) -> FontId {
    FontId::new(size, family("Inter Medium"))
}

pub(super) fn semibold(size: f32) -> FontId {
    FontId::new(size, family("Inter Semibold"))
}

pub(super) fn configure(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    crate::outputs::install_projector_font(&mut fonts);
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    for (name, data) in [
        (
            "Inter Regular",
            include_bytes!("../../assets/ui/Inter-Regular.ttf").as_slice(),
        ),
        (
            "Inter Medium",
            include_bytes!("../../assets/ui/Inter-Medium.ttf"),
        ),
        (
            "Inter Semibold",
            include_bytes!("../../assets/ui/Inter-SemiBold.ttf"),
        ),
        ("Phosphor", include_bytes!("../../assets/ui/Phosphor.ttf")),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(data).into());
        let key = if name == "Inter Regular" {
            FontFamily::Proportional
        } else {
            family(name)
        };
        let mut faces = vec![name.to_owned()];
        if name != "Phosphor" {
            faces.extend(fallbacks.iter().cloned());
        }
        fonts.families.insert(key, faces);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.interact_size.y = 28.0;
    style.text_styles.extend([
        (TextStyle::Heading, semibold(20.0)),
        (TextStyle::Body, FontId::proportional(13.0)),
        (TextStyle::Button, medium(13.0)),
        (TextStyle::Small, FontId::proportional(11.0)),
    ]);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = INSET;
    visuals.faint_bg_color = ELEVATED;
    visuals.window_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    for (widget, fill, stroke, foreground) in [
        (&mut visuals.widgets.noninteractive, PANEL, DIVIDER, TEXT),
        (&mut visuals.widgets.inactive, ELEVATED, DIVIDER, TEXT),
        (
            &mut visuals.widgets.hovered,
            Color32::from_rgb(47, 50, 58),
            DIVIDER,
            TEXT,
        ),
        (&mut visuals.widgets.active, SELECTED, ACCENT, TEXT),
        (&mut visuals.widgets.open, ELEVATED, ACCENT, TEXT),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, stroke);
        widget.fg_stroke = Stroke::new(1.0_f32, foreground);
        widget.corner_radius = CornerRadius::same(8);
        widget.expansion = 0.0;
    }
    style.visuals = visuals;
    ctx.set_style(style);
}

pub(super) fn panel(fill: Color32, margin: i8) -> Frame {
    Frame::new().fill(fill).inner_margin(Margin::same(margin))
}

pub(super) fn card(fill: Color32, border: Color32, margin: i8) -> Frame {
    panel(fill, margin)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(8)
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub(super) enum Icon {
    Song = 0xe340,
    Scripture = 0xe0e6,
    Screen = 0xe32e,
    Broadcast = 0xe0f2,
    Timer = 0xe492,
    Media = 0xe2ca,
    Slide = 0xe654,
    Play = 0xe3d0,
    Edit = 0xe3b4,
    Setup = 0xe270,
    Add = 0xe3d4,
    Stop = 0xe46c,
    Preview = 0xe220,
    Drawer = 0xe4aa,
    Inspector = 0xe434,
    Library = 0xe758,
    Grid = 0xe464,
    List = 0xe2f2,
}

impl Icon {
    fn character(self) -> char {
        char::from_u32(self as u32).expect("Phosphor code point")
    }
}

pub(super) fn glyph(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

pub(super) fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon.character(),
        FontId::new(rect.width(), family("Phosphor")),
        color,
    );
}

pub(super) fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let color = if selected { ACCENT } else { TEXT };
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &icon.character().to_string(),
        0.0,
        egui::TextFormat {
            font_id: FontId::new(20.0, family("Phosphor")),
            color,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        label,
        6.0,
        egui::TextFormat {
            font_id: medium(13.0),
            color,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    let mut button = Button::new(job).frame_when_inactive(selected);
    if selected {
        button = button.fill(SELECTED);
    }
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, selected, label));
    focus_outline(ui, &response);
    response
}

pub(super) fn focus_outline(ui: &Ui, response: &egui::Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(1.0),
            8,
            Stroke::new(2.0_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
}

pub(super) fn primary(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    if !enabled {
        return ui.add_enabled(false, Button::new(RichText::new(label).color(MUTED)));
    }
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (widget, fill) in [
            (&mut widgets.inactive, ACCENT),
            (&mut widgets.hovered, Color32::from_rgb(124, 168, 255)),
            (&mut widgets.active, Color32::from_rgb(158, 188, 255)),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
        }
        let response = ui.add(
            Button::new(RichText::new(label).font(medium(13.0)).color(BACKGROUND))
                .min_size(Vec2::new(86.0, 28.0)),
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect.shrink(2.0),
                6,
                Stroke::new(1.0_f32, BACKGROUND),
                StrokeKind::Inside,
            );
        }
        response
    })
    .inner
}

pub(super) fn secondary(ui: &mut Ui, value: impl Into<String>) {
    ui.label(RichText::new(value).color(MUTED));
}
