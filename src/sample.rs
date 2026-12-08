use std::fs;
use std::path::Path;

use crate::core::{Content, Item, Presentation, Store};

const SAMPLE_ID: &str = "showsure-rehearsal-sample";

pub fn install(data_root: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
    let store = match data_root {
        Some(path) => Store::new(path.to_path_buf()),
        None => Store::local()?,
    };
    match store.open(SAMPLE_ID) {
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let media = store.root().join("sample-media");
    fs::create_dir_all(&media)?;
    let welcome = media.join("welcome.png");
    let video = media.join("rehearsal.mp4");
    fs::write(&welcome, include_bytes!("../assets/sample/welcome.png"))?;
    fs::write(&video, include_bytes!("../assets/sample/rehearsal.mp4"))?;

    let mut service = Presentation::new("ShowSure rehearsal sample");
    service.id = SAMPLE_ID.to_owned();
    service.items = vec![
        Item::single("Welcome image", Content::Image { path: welcome }),
        Item::single("Service starts in", Content::Countdown { seconds: 15 }),
        Item::song(
            "Morning prayer",
            "[Verse 1]\nHere in the quiet, we bring you our praise\nGuide us in mercy through all of our days\n\n[Chorus]\nWe lift our voices, we lift our hearts\nTeach us to love wherever we are\n\n[Verse 2]\nGive us the courage to listen and pray\nHelp us to serve in the work of today\n\n[Chorus]\nWe lift our voices, we lift our hearts\nTeach us to love wherever we are",
        ),
        crate::scripture::lookup("Psalm 100:1-3")?,
        Item::single(
            "Eight-second video and test tone",
            Content::Video { path: video },
        ),
        Item::single(
            "Speaker name",
            Content::Overlay {
                text: "Alex Rivera".into(),
                subtitle: "Service host".into(),
            },
        ),
        Item::single(
            "Announcements",
            Content::Overlay {
                text: "Welcome, everyone".into(),
                subtitle: "Please join us after the service".into(),
            },
        ),
    ];
    store.save(&mut service)?;
    Ok(())
}
