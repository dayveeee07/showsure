use super::*;
use crate::core::model::{
    Bounds, ContentType, Element, ElementContent, ElementId, Layer, LibraryContent, LibraryItemId,
    Shape, TemplateId,
};
use crate::core::{Content, ImageFit, Item, Layout, SlideBackground};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("showsure-v2-test-{}", unique_id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn store(&self) -> Store {
        Store::new(self.0.clone())
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn song() -> Item {
    Item::song(
        "Morning song",
        "[Verse 1]\r\nWe gather again.\r\n\r\n[Chorus] x2\r\nOur voices rise.\r\nC G Am F\r\nAuthor: Test team",
    )
}

#[test]
fn numbers_saved_unnamed_song_slides_without_changing_sections() {
    let directory = TestDirectory::new();
    let store = directory.store();
    let lyrics =
        "First line\nSecond line\nThird line\nFourth line\nFifth line\n\n[Chorus]\nWe sing";
    let mut playlist = Presentation::new("Sunday");
    playlist.items.push(Item::song("Song", lyrics));
    store.save(&mut playlist).unwrap();
    let reopened = store.open(&playlist.id).unwrap();
    let song = &reopened.items[0];

    assert_eq!(song.cues, playlist.items[0].cues);
    assert_eq!(song.original.as_deref(), Some(lyrics));
    assert_eq!(song.slide_label(0), "1");
    assert_eq!(song.slide_label(1), "2");
    assert_eq!(song.slide_label(2), "Chorus");

    let mut session = crate::core::Session::default();
    session.select(&reopened, 0, 0);
    session.publish();
    assert_eq!(session.live_neighbor(1).unwrap().slide_label, "2");
}

#[test]
fn reopens_authored_full_frame_backgrounds_for_the_operator_preview() {
    let directory = TestDirectory::new();
    let store = directory.store();
    let mut playlist = Presentation::new("Sunday");
    playlist.items.push(song());
    store.save(&mut playlist).unwrap();
    let background = PathBuf::from("background.png");
    store
        .write(|state| {
            let LibraryContent::Song { slides, .. } = &mut state.content.items[0].content else {
                panic!("Expected a song");
            };
            let slide = &mut slides[0];
            let bounds = Bounds {
                x: 0.0,
                y: 0.0,
                width: slide.canvas.width as f32,
                height: slide.canvas.height as f32,
            };
            slide.elements.extend([
                Element {
                    id: ElementId::new("background-color"),
                    layer: Layer::Background,
                    bounds,
                    opacity: 0.5,
                    content: ElementContent::Shape {
                        shape: Shape::Rectangle,
                        fill: [24, 42, 67, 255],
                    },
                },
                Element {
                    id: ElementId::new("background-image"),
                    layer: Layer::Background,
                    bounds,
                    opacity: 1.0,
                    content: ElementContent::Image {
                        path: background.clone(),
                        fit: ImageFit::Cover,
                    },
                },
            ]);
            Ok(())
        })
        .unwrap();

    let mut reopened = store.open(&playlist.id).unwrap();
    assert_eq!(
        reopened.items[0].cues[0].backgrounds,
        [
            SlideBackground::Color([24, 42, 67, 128]),
            SlideBackground::Image {
                path: background,
                fit: ImageFit::Cover,
                opacity: 255
            },
        ]
    );
    assert!(reopened.items[0].cues[1].backgrounds.is_empty());
    reopened.items[0].replace_song(song());
    store.save(&mut reopened).unwrap();
    assert_eq!(
        store.open(&playlist.id).unwrap().items[0].cues,
        reopened.items[0].cues
    );
}

#[test]
fn remembers_the_open_playlist_and_retains_unplaced_library_items() {
    let directory = TestDirectory::new();
    let store = directory.store();
    assert!(store.last_opened_playlist().unwrap().is_none());
    let mut first = Presentation::new("Sunday");
    first.items.push(song());
    store.save(&mut first).unwrap();
    let mut second = Presentation::new("Midweek");
    store.save(&mut second).unwrap();
    store.remember_opened_playlist(&first.id).unwrap();
    assert_eq!(store.recent().unwrap()[0].id, second.id);

    let mut edited = store.open(&first.id).unwrap();
    let original = edited.items.remove(0);
    store.save(&mut edited).unwrap();
    let reopened = directory.store();
    assert_eq!(reopened.last_opened_playlist().unwrap(), Some(first.id));
    assert_eq!(reopened.library().unwrap()[0].cues, original.cues);
}

#[test]
fn starts_fresh_and_saves_mixed_content_without_touching_v1() {
    let directory = TestDirectory::new();
    let legacy = directory.0.join("presentations");
    fs::create_dir(&legacy).unwrap();
    let legacy_service = legacy.join("old-service.json");
    let legacy_room = directory.0.join("room.json");
    let legacy_backup = directory.0.join("room.json.bak");
    for (file, bytes) in [
        (&legacy_service, b"legacy service".as_slice()),
        (&legacy_room, b"legacy room"),
        (&legacy_backup, b"legacy backup"),
    ] {
        fs::write(file, bytes).unwrap();
    }

    let store = directory.store();
    assert!(store.recent().unwrap().is_empty());
    assert_eq!(store.load_room().unwrap(), Room::default());
    assert!(!store.root().exists());

    let mut service = Presentation::new("Sunday");
    service.items = vec![
        song(),
        song(),
        crate::scripture::lookup("Psalm 100:1–2").unwrap(),
        Item::single(
            "Image",
            Content::Image {
                path: r"D:\missing\slide.png".into(),
            },
        ),
        Item::single(
            "Video",
            Content::Video {
                path: "relative/video.mp4".into(),
            },
        ),
        Item::single("Timer", Content::Countdown { seconds: 95 }),
        Item::single(
            "Overlay",
            Content::Overlay {
                text: "Test host".into(),
                subtitle: "Welcome".into(),
            },
        ),
        Item::single("Blank", Content::Blank),
    ];
    store.save(&mut service).unwrap();
    let mut room = Room {
        projector_monitor: Some(r"\\.\DISPLAY2".into()),
        obs_port: 19617,
        name: "Hall".into(),
        ..Room::default()
    };
    room.projector_layout = Layout::LowerThird;
    room.obs_layout = Layout::Fullscreen;
    store.save_room(&room).unwrap();
    let state = store.load().unwrap().state;
    assert_eq!(state.schema_version, SCHEMA_VERSION);
    assert_eq!(state.content.items.len(), 8);
    assert_eq!(state.content.templates.len(), 2);
    assert_eq!(state.room.outputs.len(), 2);
    assert_ne!(service.items[0].library_id, service.items[1].library_id);
    assert_eq!(
        service.items[0].cues[1].content,
        service.items[0].cues[2].content
    );
    assert_ne!(service.items[0].cues[1].id, service.items[0].cues[2].id);
    let reopened = directory.store();
    assert_eq!(reopened.open(&service.id).unwrap(), service);
    assert_eq!(reopened.load_room().unwrap(), room);
    assert_eq!(fs::read(legacy_service).unwrap(), b"legacy service");
    assert_eq!(fs::read(legacy_room).unwrap(), b"legacy room");
    assert_eq!(fs::read(legacy_backup).unwrap(), b"legacy backup");
}

#[test]
fn preserves_identity_during_edit_and_reorder_and_copies_only_local_arrangements() {
    let directory = TestDirectory::new();
    let store = directory.store();
    let mut service = Presentation::new("Sunday");
    service.items = vec![song(), Item::single("Blank", Content::Blank)];
    store.save(&mut service).unwrap();
    let item_id = service.items[0].library_id.clone();
    let occurrence_id = service.items[0].occurrence_id.clone();
    let slide_id = service.items[0].cues[0].id.clone();

    service.items[0].replace_song(Item::song(
        "Morning song (edited)",
        "[Verse 1]\nEdited first verse.",
    ));
    service.items.swap(0, 1);
    store.save(&mut service).unwrap();
    let reopened = directory.store().open(&service.id).unwrap();
    assert_eq!(reopened.items[1].library_id, item_id);
    assert_eq!(reopened.items[1].occurrence_id, occurrence_id);
    assert_eq!(reopened.items[1].cues[0].id, slide_id);

    let mut duplicate = reopened.duplicate("Next Sunday");
    duplicate.items[1].cues[0].content = Content::Text {
        text: "Local arrangement".into(),
        reference: None,
    };
    store.save(&mut duplicate).unwrap();
    let copy = store.open(&duplicate.id).unwrap();
    let original = store.open(&service.id).unwrap();
    assert!(copy.items[1].detached);
    assert_eq!(copy.items[1].library_id, item_id);
    assert_ne!(copy.items[1].occurrence_id, occurrence_id);
    assert_ne!(
        copy.items[1].cues[0].content,
        original.items[1].cues[0].content
    );

    let mut another = copy.duplicate("Another service");
    store.save(&mut another).unwrap();
    assert_eq!(store.open(&another.id).unwrap(), another);
    assert!(another.items[1].detached);
    assert_eq!(another.items[1].library_id, item_id);

    duplicate.items[1].replace_song(Item::song("Independent title", "[Verse 1]\nAnother line."));
    store.save(&mut duplicate).unwrap();
    assert_ne!(duplicate.items[1].library_id, item_id);
    assert_eq!(
        duplicate.items[1].occurrence_id,
        copy.items[1].occurrence_id
    );
    assert_eq!(store.open(&service.id).unwrap(), original);
}

#[test]
fn ignores_interrupted_first_publish_and_recovers_backup_only_without_changing_backup() {
    let directory = TestDirectory::new();
    let store = directory.store();
    fs::create_dir(store.root()).unwrap();
    fs::write(store.root().join("state.interrupted.tmp"), b"{partial").unwrap();
    assert!(store.recent().unwrap().is_empty());
    let mut service = Presentation::new("First");
    store.save(&mut service).unwrap();
    let mut another = Presentation::new("Second");
    store.save(&mut another).unwrap();
    let backup = store.root().join("state.json.bak");
    let backup_bytes = fs::read(&backup).unwrap();
    fs::remove_file(store.root().join("state.json")).unwrap();
    assert_eq!(store.recent().unwrap(), vec![service.clone()]);
    store.save(&mut another).unwrap();
    assert_eq!(fs::read(backup).unwrap(), backup_bytes);
    assert_eq!(store.recent().unwrap(), vec![another, service]);
}

#[test]
fn protects_unknown_future_state_and_unrecoverable_copies() {
    let directory = TestDirectory::new();
    let store = directory.store();
    let mut service = Presentation::new("First");
    store.save(&mut service).unwrap();
    store
        .save_room(&Room {
            name: "Second".into(),
            ..Room::default()
        })
        .unwrap();
    let primary = store.root().join("state.json");
    let backup = store.root().join("state.json.bak");
    let original_backup = fs::read(&backup).unwrap();
    let future = br#"{"schema_version":3,"content":{"different":true}}"#;
    fs::write(&primary, future).unwrap();
    let error = store.save_room(&Room::default()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    assert!(error.to_string().contains("schema version 3"));
    assert_eq!(fs::read(&primary).unwrap(), future);
    assert_eq!(fs::read(&backup).unwrap(), original_backup);

    fs::write(&primary, b"damaged primary").unwrap();
    fs::write(&backup, b"damaged backup").unwrap();
    let error = store.save(&mut service).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("state.json.bak") && message.contains("Restore a valid"));
    assert_eq!(fs::read(primary).unwrap(), b"damaged primary");
    assert_eq!(fs::read(backup).unwrap(), b"damaged backup");
}

#[test]
fn rejects_a_concurrent_writer_and_can_retry_after_the_lock_releases() {
    let directory = TestDirectory::new();
    let store = directory.store();
    fs::create_dir(store.root()).unwrap();
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(store.root().join("state.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert_eq!(
        store.save_room(&Room::default()).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    assert!(!store.root().join("state.json").exists());
    drop(lock);
    store.save_room(&Room::default()).unwrap();
    assert!(store.root().join("state.json").is_file());
}

#[test]
fn state_validation_rejects_duplicate_ids_and_dangling_references() {
    let directory = TestDirectory::new();
    let store = directory.store();
    let mut service = Presentation::new("Sunday");
    service.items = vec![song(), song()];
    store.save(&mut service).unwrap();
    let state = store.load().unwrap().state;
    let mut invalid = state.clone();
    invalid.content.playlists[0].occurrences[1].id =
        invalid.content.playlists[0].occurrences[0].id.clone();
    assert!(invalid.validate().unwrap_err().contains("duplicate ID"));

    let mut invalid = state.clone();
    invalid.content.playlists[0].occurrences[0].item_id = LibraryItemId::new("missing");
    assert!(
        invalid
            .validate()
            .unwrap_err()
            .contains("missing library item")
    );

    let mut invalid = state;
    invalid.content.styles[0]
        .template_overrides
        .insert(ContentType::Song, TemplateId::new("missing"));
    assert!(invalid.validate().unwrap_err().contains("missing template"));
}
