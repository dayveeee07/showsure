use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

pub const SCHEMA_VERSION: u32 = 2;

macro_rules! ids {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    )+};
}

ids!(
    PlaylistId,
    LibraryItemId,
    OccurrenceId,
    SlideId,
    ElementId,
    TemplateId,
    StyleId,
    OutputId
);

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct State {
    pub schema_version: u32,
    pub content: ContentLibrary,
    pub room: Room,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_opened_playlist: Option<PlaylistId>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ContentLibrary {
    pub playlists: Vec<Playlist>,
    pub items: Vec<LibraryItem>,
    pub templates: Vec<Template>,
    pub styles: Vec<Style>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Playlist {
    pub id: PlaylistId,
    pub title: String,
    pub occurrences: Vec<Occurrence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Occurrence {
    pub id: OccurrenceId,
    pub item_id: LibraryItemId,
    pub arrangement: Option<Arrangement>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Arrangement {
    pub slides: Vec<Slide>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct LibraryItem {
    pub id: LibraryItemId,
    pub title: String,
    // Keep metadata even on unusual legacy items that have no original lyric paste.
    pub credits: Vec<String>,
    pub chords: Vec<String>,
    pub content: LibraryContent,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Song,
    Presentation,
    Scripture,
    Media,
    Timer,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LibraryContent {
    Song {
        raw_lyrics: String,
        slides: Vec<Slide>,
    },
    Presentation {
        slides: Vec<Slide>,
    },
    Scripture {
        slides: Vec<Slide>,
    },
    Media {
        slide: Slide,
    },
    Timer {
        slide: Slide,
    },
}

impl LibraryContent {
    pub fn slides(&self) -> &[Slide] {
        match self {
            Self::Song { slides, .. }
            | Self::Presentation { slides }
            | Self::Scripture { slides } => slides,
            Self::Media { slide } | Self::Timer { slide } => std::slice::from_ref(slide),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Slide {
    pub id: SlideId,
    pub label: String,
    pub canvas: Canvas,
    pub elements: Vec<Element>,
    pub intent: SlideIntent,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SlideIntent {
    Slide {
        body: Option<String>,
        scripture: Option<ScriptureReference>,
    },
    Media {
        source: MediaSource,
    },
    Countdown {
        seconds: u32,
    },
    Blank,
    Overlay {
        text: String,
        subtitle: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ScriptureReference {
    /// The saved display reference, including any edition suffix originally shown.
    pub reference: String,
    pub edition: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MediaSource {
    pub path: PathBuf,
    pub kind: MediaKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Background,
    Media,
    Slides,
    Overlays,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Element {
    pub id: ElementId,
    pub layer: Layer,
    pub bounds: Bounds,
    pub opacity: f32,
    pub content: ElementContent,
}

pub type Rgba = [u8; 4];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ElementContent {
    Text {
        source: TextSource,
        font: String,
        size: f32,
        color: Rgba,
        alignment: TextAlignment,
    },
    Image {
        path: PathBuf,
        fit: ImageFit,
    },
    Shape {
        shape: Shape,
        fill: Rgba,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSource {
    Static(String),
    Binding(TextBinding),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextBinding {
    SlideBody,
    ScriptureReference,
    TimerValue,
    OverlayTitle,
    OverlaySubtitle,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    Contain,
    Cover,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Rectangle,
    Ellipse,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Template {
    pub id: TemplateId,
    pub title: String,
    pub canvas: Canvas,
    /// Elements are stored in draw order within each layer.
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Style {
    pub id: StyleId,
    pub title: String,
    pub default_template: TemplateId,
    pub template_overrides: BTreeMap<ContentType, TemplateId>,
    pub visibility: LayerVisibility,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LayerVisibility {
    pub background: bool,
    pub media: bool,
    pub slides: bool,
    pub overlays: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Room {
    pub name: String,
    pub outputs: Vec<Output>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Output {
    pub id: OutputId,
    pub name: String,
    pub enabled: bool,
    pub style_id: StyleId,
    pub transport: OutputTransport,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutputTransport {
    PhysicalDisplay {
        monitor_id: Option<String>,
    },
    BrowserOutput {
        port: u16,
    },
    Ndi {
        source_name: String,
        resolution: Canvas,
        frame_rate: FrameRate,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FrameRate {
    pub numerator: u32,
    pub denominator: u32,
}

impl State {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "Unsupported schema version {}",
                self.schema_version
            ));
        }

        let library = &self.content;
        unique_ids(
            "playlists",
            library
                .playlists
                .iter()
                .map(|playlist| playlist.id.as_str()),
        )?;
        let items = unique_ids(
            "library items",
            library.items.iter().map(|item| item.id.as_str()),
        )?;
        let templates = unique_ids(
            "templates",
            library
                .templates
                .iter()
                .map(|template| template.id.as_str()),
        )?;
        let styles = unique_ids(
            "styles",
            library.styles.iter().map(|style| style.id.as_str()),
        )?;
        unique_ids(
            "outputs",
            self.room.outputs.iter().map(|output| output.id.as_str()),
        )?;

        for item in &library.items {
            item.validate()?;
        }
        for playlist in &library.playlists {
            playlist.validate(&items)?;
        }
        for template in &library.templates {
            validate_elements(template.id.as_str(), template.canvas, &template.elements)?;
        }
        for style in &library.styles {
            for template in
                std::iter::once(&style.default_template).chain(style.template_overrides.values())
            {
                require_reference(style.id.as_str(), "template", template.as_str(), &templates)?;
            }
        }
        for output in &self.room.outputs {
            require_reference(
                output.id.as_str(),
                "style",
                output.style_id.as_str(),
                &styles,
            )?;
            if let OutputTransport::Ndi {
                source_name,
                resolution,
                frame_rate,
            } = &output.transport
                && (source_name.trim().is_empty()
                    || !resolution.valid()
                    || frame_rate.numerator == 0
                    || frame_rate.denominator == 0)
            {
                return Err(format!("{}: invalid NDI configuration", output.id.as_str()));
            }
        }
        Ok(())
    }
}

impl Playlist {
    fn validate(&self, items: &HashSet<&str>) -> Result<(), String> {
        unique_ids(
            self.id.as_str(),
            self.occurrences.iter().map(|entry| entry.id.as_str()),
        )?;
        for occurrence in &self.occurrences {
            let owner = occurrence.id.as_str();
            require_reference(owner, "library item", occurrence.item_id.as_str(), items)?;
            if let Some(arrangement) = &occurrence.arrangement {
                validate_slides(owner, &arrangement.slides)?;
            }
        }
        Ok(())
    }
}

impl LibraryItem {
    fn validate(&self) -> Result<(), String> {
        let owner = self.id.as_str();
        let valid = match &self.content {
            LibraryContent::Scripture { slides } => {
                !slides.is_empty()
                    && slides.iter().all(|slide| {
                        matches!(
                            &slide.intent,
                            SlideIntent::Slide {
                                body: Some(_),
                                scripture: Some(_)
                            }
                        )
                    })
            }
            LibraryContent::Media { slide } => matches!(slide.intent, SlideIntent::Media { .. }),
            LibraryContent::Timer { slide } => {
                matches!(slide.intent, SlideIntent::Countdown { .. })
            }
            LibraryContent::Song { .. } | LibraryContent::Presentation { .. } => true,
        };
        if !valid {
            return Err(format!(
                "{owner}: slide payload does not match the library content type"
            ));
        }
        validate_slides(owner, self.content.slides())
    }
}

impl Canvas {
    fn valid(self) -> bool {
        self.width > 0 && self.height > 0
    }
}

fn validate_slides(owner: &str, slides: &[Slide]) -> Result<(), String> {
    unique_ids(owner, slides.iter().map(|slide| slide.id.as_str()))?;
    for slide in slides {
        validate_elements(slide.id.as_str(), slide.canvas, &slide.elements)?;
    }
    Ok(())
}

fn validate_elements(owner: &str, canvas: Canvas, elements: &[Element]) -> Result<(), String> {
    if !canvas.valid() {
        return Err(format!("{owner}: invalid canvas dimensions"));
    }
    unique_ids(owner, elements.iter().map(|element| element.id.as_str()))?;
    for element in elements {
        let Bounds {
            x,
            y,
            width,
            height,
        } = element.bounds;
        if ![x, y, width, height].into_iter().all(f32::is_finite)
            || width <= 0.0
            || height <= 0.0
            || !(0.0..=1.0).contains(&element.opacity)
        {
            return Err(format!(
                "{owner}: invalid geometry or opacity for element {}",
                element.id.as_str()
            ));
        }
        if let ElementContent::Text { size, .. } = &element.content
            && (!size.is_finite() || *size <= 0.0)
        {
            return Err(format!(
                "{owner}: invalid text size for element {}",
                element.id.as_str()
            ));
        }
    }
    Ok(())
}

fn unique_ids<'a>(
    owner: &str,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<HashSet<&'a str>, String> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.trim().is_empty() {
            return Err(format!("{owner}: empty ID"));
        }
        if !seen.insert(id) {
            return Err(format!("{owner}: duplicate ID {id:?}"));
        }
    }
    Ok(seen)
}

fn require_reference(
    owner: &str,
    kind: &str,
    id: &str,
    targets: &HashSet<&str>,
) -> Result<(), String> {
    if targets.contains(id) {
        Ok(())
    } else {
        Err(format!("{owner}: missing {kind} {id:?}"))
    }
}
