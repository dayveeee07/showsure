use eframe::egui::{
    self, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Painter, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2,
};

pub(super) const BACKGROUND: Color32 = Color32::from_rgb(16, 19, 25);
pub(super) const PANEL: Color32 = Color32::from_rgb(26, 33, 44);
pub(super) const RAIL: Color32 = Color32::from_rgb(20, 25, 34);
pub(super) const DIVIDER: Color32 = Color32::from_rgb(43, 54, 70);
pub(super) const INSET: Color32 = Color32::from_rgb(10, 15, 23);
pub(super) const TEXT: Color32 = Color32::from_rgb(244, 247, 251);
pub(super) const MUTED: Color32 = Color32::from_rgb(181, 191, 205);
pub(super) const ACTION: Color32 = Color32::from_rgb(40, 93, 200);
pub(super) const ACCENT: Color32 = Color32::from_rgb(126, 175, 255);
pub(super) const ACTIVE: Color32 = Color32::from_rgb(130, 221, 181);
pub(super) const ATTENTION: Color32 = Color32::from_rgb(255, 198, 120);

pub(super) fn configure(ctx: &egui::Context) {
    if let Some(windows) = std::env::var_os("WINDIR")
        && let Ok(bytes) =
            std::fs::read(std::path::PathBuf::from(windows).join("Fonts/segoeui.ttf"))
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("Segoe UI".into(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Segoe UI".into());
        ctx.set_fonts(fonts);
    }
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(9.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.interact_size.y = 32.0;
    for (text_style, size) in [
        (TextStyle::Heading, 21.0),
        (TextStyle::Body, 15.0),
        (TextStyle::Button, 14.0),
        (TextStyle::Small, 12.0),
    ] {
        style
            .text_styles
            .insert(text_style, FontId::new(size, FontFamily::Proportional));
    }
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = INSET;
    visuals.faint_bg_color = PANEL;
    visuals.override_text_color = Some(TEXT);
    visuals.window_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.window_corner_radius = CornerRadius::same(15);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.selection.bg_fill = Color32::from_rgb(34, 58, 98);
    visuals.selection.stroke = Stroke::new(1.5_f32, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(33, 42, 56);
    visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, DIVIDER);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 55, 73);
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.bg_fill = Color32::from_rgb(38, 70, 124);
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, ACCENT);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
        &mut visuals.widgets.noninteractive,
    ] {
        widget.corner_radius = CornerRadius::same(8);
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
        .corner_radius(CornerRadius::same(13))
}

pub(super) fn rail() -> Frame {
    card(RAIL, DIVIDER, 14)
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Song,
    Scripture,
    Screen,
    Broadcast,
    Timer,
    Media,
    Slide,
    Play,
}

pub(super) fn glyph(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

pub(super) fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let p = |x: f32, y: f32| rect.min + Vec2::new(x * rect.width(), y * rect.height());
    let stroke = Stroke::new(1.4_f32, color);
    let path = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    let box_at = |a: Pos2, b: Pos2| {
        painter.rect_stroke(Rect::from_min_max(a, b), 2, stroke, StrokeKind::Inside)
    };
    match icon {
        Icon::Song => {
            path(&[(0.36, 0.73), (0.36, 0.26), (0.81, 0.16), (0.81, 0.63)]);
            painter.circle_filled(p(0.24, 0.75), rect.width() * 0.13, color);
            painter.circle_filled(p(0.69, 0.65), rect.width() * 0.13, color);
        }
        Icon::Scripture => {
            path(&[
                (0.50, 0.33),
                (0.28, 0.22),
                (0.10, 0.27),
                (0.10, 0.77),
                (0.29, 0.72),
                (0.50, 0.82),
                (0.72, 0.72),
                (0.90, 0.77),
                (0.90, 0.27),
                (0.72, 0.22),
                (0.50, 0.33),
                (0.50, 0.82),
            ]);
        }
        Icon::Screen => {
            box_at(p(0.09, 0.16), p(0.91, 0.69));
            path(&[(0.5, 0.69), (0.5, 0.86)]);
            path(&[(0.30, 0.86), (0.70, 0.86)]);
        }
        Icon::Broadcast => {
            box_at(p(0.10, 0.17), p(0.90, 0.82));
            path(&[(0.25, 0.66), (0.75, 0.66)]);
            path(&[(0.38, 0.49), (0.62, 0.49)]);
        }
        Icon::Timer => {
            painter.circle_stroke(p(0.50, 0.52), rect.width() * 0.34, stroke);
            path(&[(0.50, 0.32), (0.50, 0.53), (0.65, 0.60)]);
        }
        Icon::Media => {
            box_at(p(0.10, 0.17), p(0.90, 0.82));
            painter.circle_filled(p(0.35, 0.40), rect.width() * 0.07, color);
            path(&[(0.22, 0.73), (0.58, 0.47), (0.78, 0.73)]);
        }
        Icon::Slide => {
            box_at(p(0.12, 0.17), p(0.88, 0.82));
            path(&[(0.30, 0.42), (0.70, 0.42)]);
            path(&[(0.30, 0.59), (0.58, 0.59)]);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.33, 0.18), p(0.80, 0.50), p(0.33, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
    }
}

pub(super) fn primary(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(label).color(TEXT).strong())
            .fill(ACTION)
            .min_size(Vec2::new(88.0, 34.0)),
    )
}

pub(super) fn secondary(ui: &mut Ui, value: impl Into<String>) {
    ui.label(RichText::new(value).color(MUTED));
}
