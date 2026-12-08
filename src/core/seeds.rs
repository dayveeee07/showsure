use super::Layout;
use super::model::*;

pub(super) const DESIGN_CANVAS: Canvas = Canvas {
    width: 1920,
    height: 1080,
};
const FULL_FRAME_TEMPLATE: &str = "builtin/template/full-frame";
const LOWER_THIRD_TEMPLATE: &str = "builtin/template/lower-third";
const FULLSCREEN_STYLE: &str = "builtin/style/fullscreen";
const LOWER_THIRD_STYLE: &str = "builtin/style/lower-third";
const BROWSER_LOWER_THIRD_STYLE: &str = "builtin/style/browser-lower-third";

pub(super) fn configured_room(room: super::Room) -> Room {
    let projector_style = match room.projector_layout {
        Layout::Fullscreen => FULLSCREEN_STYLE,
        Layout::LowerThird => LOWER_THIRD_STYLE,
    };
    let browser_style = match room.obs_layout {
        Layout::Fullscreen => FULLSCREEN_STYLE,
        Layout::LowerThird => BROWSER_LOWER_THIRD_STYLE,
    };
    Room {
        name: room.name,
        outputs: vec![
            Output {
                id: OutputId::new("builtin/output/projector"),
                name: "Projector".into(),
                enabled: true,
                style_id: StyleId::new(projector_style),
                transport: OutputTransport::PhysicalDisplay {
                    monitor_id: room.projector_monitor,
                },
            },
            Output {
                id: OutputId::new("builtin/output/browser"),
                name: "OBS Browser Source".into(),
                enabled: true,
                style_id: StyleId::new(browser_style),
                transport: OutputTransport::BrowserOutput {
                    port: room.obs_port,
                },
            },
        ],
    }
}

pub(super) fn seed_styles() -> Vec<Style> {
    [
        (FULLSCREEN_STYLE, "Full screen", FULL_FRAME_TEMPLATE, true),
        (LOWER_THIRD_STYLE, "Lower third", LOWER_THIRD_TEMPLATE, true),
        (
            BROWSER_LOWER_THIRD_STYLE,
            "Browser lower third",
            LOWER_THIRD_TEMPLATE,
            false,
        ),
    ]
    .into_iter()
    .map(|(id, title, template, media)| Style {
        id: StyleId::new(id),
        title: title.into(),
        default_template: TemplateId::new(template),
        template_overrides: Default::default(),
        visibility: LayerVisibility {
            background: true,
            media,
            slides: true,
            overlays: true,
        },
    })
    .collect()
}

pub(super) fn seed_templates() -> Vec<Template> {
    const TEXT: Rgba = [244, 247, 251, 255];
    const ACCENT: Rgba = [179, 206, 251, 255];
    [
        (
            FULL_FRAME_TEMPLATE,
            "Full screen",
            [173.0, 97.0, 1574.0, 812.0],
            [173.0, 909.0, 1574.0, 74.0],
            111.0,
            48.0,
        ),
        (
            LOWER_THIRD_TEMPLATE,
            "Lower third",
            [173.0, 500.0, 1574.0, 410.0],
            [173.0, 910.0, 1574.0, 84.0],
            75.0,
            32.0,
        ),
    ]
    .into_iter()
    .map(
        |(id, title, body, reference, size, reference_size)| Template {
            id: TemplateId::new(id),
            title: title.into(),
            canvas: DESIGN_CANVAS,
            elements: vec![
                bound_text(
                    "body",
                    TextBinding::SlideBody,
                    body,
                    size,
                    TEXT,
                    TextAlignment::Center,
                ),
                bound_text(
                    "reference",
                    TextBinding::ScriptureReference,
                    reference,
                    reference_size,
                    ACCENT,
                    TextAlignment::Center,
                ),
                bound_text(
                    "timer",
                    TextBinding::TimerValue,
                    body,
                    size,
                    TEXT,
                    TextAlignment::Center,
                ),
                bound_text(
                    "overlay-title",
                    TextBinding::OverlayTitle,
                    [115.0, 918.0, 1690.0, 58.0],
                    42.0,
                    TEXT,
                    TextAlignment::Left,
                ),
                bound_text(
                    "overlay-subtitle",
                    TextBinding::OverlaySubtitle,
                    [115.0, 976.0, 1690.0, 48.0],
                    28.0,
                    ACCENT,
                    TextAlignment::Left,
                ),
            ],
        },
    )
    .collect()
}

fn bound_text(
    id: &str,
    binding: TextBinding,
    [x, y, width, height]: [f32; 4],
    size: f32,
    color: Rgba,
    alignment: TextAlignment,
) -> Element {
    let layer = match binding {
        TextBinding::OverlayTitle | TextBinding::OverlaySubtitle => Layer::Overlays,
        _ => Layer::Slides,
    };
    Element {
        id: ElementId::new(id),
        layer,
        bounds: Bounds {
            x,
            y,
            width,
            height,
        },
        opacity: 1.0,
        content: ElementContent::Text {
            source: TextSource::Binding(binding),
            font: "Segoe UI".into(),
            size,
            color,
            alignment,
        },
    }
}
