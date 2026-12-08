use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Context, Event, Key, UserData, ViewportBuilder, ViewportCommand};
use serde_json::Value;
use winit::platform::windows::EventLoopBuilderExtWindows;

use super::{Operator, Workspace};
use crate::core::{Content, Store};
use crate::scripture;

#[test]
#[ignore = "Requires an interactive Windows graphics session. Writes native framebuffer PNGs."]
fn windows_workspace_rehearsal() {
    let root = std::env::var_os("SHOWSURE_REHEARSAL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/acceptance/r4"));
    let root = std::path::absolute(root).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    let data = root.join(format!("rehearsal-{}", std::process::id()));
    crate::sample::install(Some(&data)).unwrap();

    let port = new_listener().local_addr().unwrap().port();
    let online = std::env::var_os("SHOWSURE_REHEARSE_ONLINE").is_some();
    let store = Store::new(data.clone());
    let mut room = store.load_room().unwrap();
    room.obs_port = port;
    store.save_room(&room).unwrap();

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
            .with_active(false),
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_any_thread(true);
        })),
        ..Default::default()
    };
    eframe::run_native(
        "ShowSure R4 desktop rehearsal",
        options,
        Box::new(move |cc| {
            let mut operator = Operator::new(cc, Some(data));
            assert!(operator.session.live.is_none());
            operator.select(2, 0);
            Ok(Box::new(Rehearsal {
                operator,
                root,
                port,
                stage: 0,
                frame: 0,
                pending: false,
                started: Instant::now(),
                online,
            }))
        }),
    )
    .unwrap();
}

fn new_listener() -> TcpListener {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()
}

fn request(port: u16, path: &str, extra: &str) -> Vec<u8> {
    let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        client,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{extra}\r\n"
    )
    .unwrap();
    let mut reply = Vec::new();
    client.read_to_end(&mut reply).unwrap();
    reply
}

fn state(port: u16) -> Value {
    let bytes = request(port, "/state", "");
    let start = bytes
        .windows(4)
        .position(|line| line == b"\r\n\r\n")
        .unwrap()
        + 4;
    serde_json::from_slice(&bytes[start..]).unwrap()
}

const SHOTS: [(&str, Workspace); 16] = [
    ("show-laptop", Workspace::Show),
    ("edit-laptop", Workspace::Edit),
    ("setup-laptop", Workspace::Setup),
    ("show-maximized", Workspace::Show),
    ("edit-maximized", Workspace::Edit),
    ("setup-maximized", Workspace::Setup),
    ("show-125-percent", Workspace::Show),
    ("edit-125-percent", Workspace::Edit),
    ("setup-125-percent", Workspace::Setup),
    ("show-150-percent", Workspace::Show),
    ("edit-150-percent", Workspace::Edit),
    ("setup-150-percent", Workspace::Setup),
    ("library-laptop", Workspace::Show),
    ("slide-list-laptop", Workspace::Show),
    ("paste-song-laptop", Workspace::Show),
    ("search-song-laptop", Workspace::Show),
];

pub(super) fn record_target(response: &egui::Response, name: &'static str) {
    response.ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new(("rehearsal-target", name)), response.rect);
    });
}

fn click(input: &mut egui::RawInput, pos: egui::Pos2) {
    input.events.push(Event::PointerMoved(pos));
    for pressed in [true, false] {
        input.events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
}

struct Rehearsal {
    operator: Operator,
    root: PathBuf,
    port: u16,
    stage: usize,
    frame: usize,
    pending: bool,
    started: Instant,
    online: bool,
}

impl eframe::App for Rehearsal {
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        if (1..12).contains(&self.stage) && self.frame == 1 {
            let x = match SHOTS[self.stage].1 {
                Workspace::Show => 179.0,
                Workspace::Edit => 258.0,
                Workspace::Setup => 336.0,
            };
            click(input, egui::pos2(x, 23.0));
        }
        if self.stage == 0 && self.frame == 1 {
            input.events.push(Event::Key {
                key: Key::F5,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let target = match (self.stage, self.frame) {
            (12, 1) => "library",
            (13, 1) => {
                click(input, egui::pos2(179.0, 23.0));
                return;
            }
            (13, 3) => "slide-list",
            (13, 4..=6) => "slide-size",
            (14, 1) | (15, 5) => "add-song",
            (15, 1) => {
                input.events.push(Event::Paste(
                    "First proof of song entry\n\nSecond verse for the rehearsal".into(),
                ));
                return;
            }
            (15, 3) => "paste-song",
            (15, 7) => "search-songs",
            (15, 8) if self.online => "online-hymns",
            (15, 10) => {
                let query = if self.online {
                    "Amazing Grace"
                } else {
                    "Morning prayer"
                };
                input.events.push(Event::Text(query.into()));
                return;
            }
            (16, 1) => "add-song-result",
            _ => return,
        };
        let rect = ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("rehearsal-target", target))))
            .unwrap_or_else(|| panic!("Rehearsal control {target} was missing"));
        if target == "slide-size" {
            let offset = if self.frame == 4 { 21.0 } else { 65.0 };
            let pos = egui::pos2(rect.left() + offset, rect.center().y);
            input.events.push(Event::PointerMoved(pos));
            if self.frame != 5 {
                input.events.push(Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: self.frame == 4,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        } else {
            click(input, rect.center());
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        assert!(
            self.started.elapsed() < Duration::from_secs(60),
            "Desktop rehearsal timed out"
        );
        if self.stage >= SHOTS.len() {
            if self.stage == SHOTS.len() {
                if self.frame < 3 {
                    self.operator.update(ctx, frame);
                    self.frame += 1;
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                let playlist = self.operator.presentation.as_ref().unwrap();
                assert_eq!(playlist.items.len(), 9);
                assert_eq!(playlist.items[7].title, "First proof of song entry");
                let added = if self.online {
                    "Amazing Grace"
                } else {
                    "Morning prayer"
                };
                assert!(playlist.items[8].title.starts_with(added));
                assert_eq!(
                    self.operator
                        .store
                        .as_ref()
                        .unwrap()
                        .open(&playlist.id)
                        .unwrap()
                        .items
                        .len(),
                    9
                );
                assert!(self.operator.dialog.is_none());
                let published = state(self.port);
                assert!(
                    published["cue"]["text"]
                        .as_str()
                        .unwrap()
                        .starts_with("Here in the quiet")
                );
                println!(
                    "Paste, searched-song insertion, Library and slide display controls passed."
                );
                self.verify_outputs(ctx);
                self.stage += 1;
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let (name, workspace) = SHOTS[self.stage];
        if self.frame == 0 {
            match self.stage {
                2 => self.operator.room_draft.projector_layout = crate::core::Layout::LowerThird,
                3 => ctx.send_viewport_cmd(ViewportCommand::Maximized(true)),
                6 => {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                    ctx.set_zoom_factor(1.25);
                }
                9 => ctx.set_zoom_factor(1.50),
                12 => ctx.set_zoom_factor(1.0),
                _ => {}
            }
        }
        if self.stage == 0 && self.frame == 2 {
            self.operator.select(2, 1);
        }
        self.operator.update(ctx, frame);
        if self.pending {
            let screenshot = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let Event::Screenshot {
                        image, user_data, ..
                    } = event
                        && user_data
                            .data
                            .as_ref()
                            .and_then(|data| data.downcast_ref::<&str>())
                            == Some(&name)
                    {
                        return Some(image.clone());
                    }
                    None
                })
            });
            if let Some(image) = screenshot {
                let pixels: Vec<_> = image
                    .pixels
                    .iter()
                    .flat_map(|pixel| pixel.to_array())
                    .collect();
                image::save_buffer(
                    self.root.join(format!("{name}.png")),
                    &pixels,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                let viewport = ctx.input(|input| input.viewport().clone());
                println!(
                    "{name}: {}x{}, native scale {:?}, effective scale {:.2}, maximized {:?}",
                    image.width(),
                    image.height(),
                    viewport.native_pixels_per_point,
                    ctx.pixels_per_point(),
                    viewport.maximized
                );
                let published = state(self.port);
                assert!(
                    published["cue"]["text"]
                        .as_str()
                        .unwrap()
                        .starts_with("Here in the quiet")
                );
                if self.stage < 15 {
                    assert_eq!(
                        self.operator.session.preview.as_ref().unwrap().label,
                        "Chorus"
                    );
                }
                self.stage += 1;
                self.frame = 0;
                self.pending = false;
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
        } else if self.frame
            >= match self.stage {
                13 => 7,
                14 => 10,
                15 => 13,
                _ => 5,
            }
            && (!self.online
                || self.stage != 15
                || !matches!(
                    self.operator.hymn_catalog,
                    crate::hymnal::Catalog::Loading(_)
                ))
            && ctx.input(|input| {
                input.viewport().minimized != Some(true)
                    && input
                        .viewport()
                        .inner_rect
                        .is_some_and(|rect| rect.is_positive())
            })
        {
            assert!(
                self.operator.workspace == workspace,
                "Workspace button did not switch to {name}"
            );
            if self.stage == 12 {
                assert!(self.operator.library_open);
            }
            if self.stage == 13 {
                assert!(!self.operator.library_open);
                assert!(self.operator.slide_layout == super::workspace::SlideLayout::List);
                assert!(self.operator.slide_size > 180.0);
            }
            if self.stage == 15 && self.online {
                assert!(matches!(
                    self.operator.hymn_catalog,
                    crate::hymnal::Catalog::Ready(_)
                ));
            }
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(name)));
            self.pending = true;
        }
        self.frame += 1;
        ctx.request_repaint_after(Duration::from_millis(75));
    }
}

impl Rehearsal {
    fn verify_outputs(&mut self, ctx: &Context) {
        let op = &mut self.operator;
        op.room_draft = op.room.clone();
        let original = state(self.port);
        let revision = op.session.revision;
        op.session.rehearsal = true;
        op.session.publish();
        op.session.step_live(1);
        op.session.blank();
        op.session.clear_obs();
        op.room_draft.obs_layout = crate::core::Layout::Fullscreen;
        op.apply_room();
        op.outputs.update(ctx, &op.room, &op.session);
        assert_eq!(op.session.revision, revision);
        assert_eq!(state(self.port), original);

        op.session.rehearsal = false;
        let occupied = new_listener();
        let conflicting = occupied.local_addr().unwrap().port();
        op.room_draft.obs_port = conflicting;
        op.apply_room();
        assert!(op.room_error.is_some());
        assert_eq!(op.room.obs_port, self.port);
        assert_eq!(state(self.port), original);
        drop(occupied);

        op.room_draft.obs_port = self.port;
        op.apply_room();
        op.select(4, 0);
        op.session.publish();
        op.outputs.update(ctx, &op.room, &op.session);
        let video = state(self.port);
        let media = video["cue"]["url"].as_str().unwrap();
        let reply = request(self.port, media, "Range: bytes=0-63\r\n");
        assert!(reply.starts_with(b"HTTP/1.1 206"));
        for workspace in [Workspace::Show, Workspace::Edit, Workspace::Setup] {
            op.switch_workspace(workspace);
            op.outputs.update(ctx, &op.room, &op.session);
            assert_eq!(
                state(self.port),
                video,
                "Browser media URL and start time must stay fixed"
            );
        }
        op.session.clear_obs();
        op.outputs.update(ctx, &op.room, &op.session);
        assert!(state(self.port)["cue"].is_null());
        op.session.restore_obs();
        op.outputs.update(ctx, &op.room, &op.session);
        assert_eq!(state(self.port), video);

        op.select(0, 0);
        op.session.publish();
        op.outputs.update(ctx, &op.room, &op.session);
        let still = state(self.port);
        assert_eq!(still["cue"]["kind"], "image");
        let reply = request(self.port, still["cue"]["url"].as_str().unwrap(), "");
        assert!(reply.starts_with(b"HTTP/1.1 200"));
        op.select(1, 0);
        op.session.publish();
        op.outputs.update(ctx, &op.room, &op.session);
        let timer = state(self.port);
        op.switch_workspace(Workspace::Edit);
        op.edit_countdown(30);
        op.outputs.update(ctx, &op.room, &op.session);
        assert_eq!(
            state(self.port),
            timer,
            "Editing a timer must keep the published deadline"
        );
        assert!(matches!(
            op.session.preview.as_ref().unwrap().content,
            Content::Countdown { seconds: 30 }
        ));

        let lookup = scripture::lookup("John 3:16").unwrap();
        op.stage_quick(lookup, 0);
        assert_eq!(state(self.port), timer);
        op.session.publish();
        op.outputs.update(ctx, &op.room, &op.session);
        assert_eq!(state(self.port)["cue"]["reference"], "John 3:16 · WEBP");
        assert!(op.session.step_live(1));
        op.outputs.update(ctx, &op.room, &op.session);
        assert!(
            state(self.port)["cue"]["text"]
                .as_str()
                .unwrap()
                .starts_with("Here in the quiet")
        );

        let new_port = new_listener().local_addr().unwrap().port();
        op.room_draft.obs_port = new_port;
        op.apply_room();
        op.outputs.update(ctx, &op.room, &op.session);
        assert!(op.outputs.obs_url().is_none());
        op.outputs.start_browser(new_port);
        op.outputs.update(ctx, &op.room, &op.session);
        assert_eq!(state(new_port)["cue"]["kind"], "text");
        assert_eq!(
            op.store.as_ref().unwrap().load_room().unwrap().obs_port,
            new_port
        );

        if op.monitors.len() == 1 {
            op.room_draft.projector_monitor = Some(op.monitors[0].id.clone());
            op.apply_room();
            op.outputs.set_projector_open(true);
            op.outputs.update(ctx, &op.room, &op.session);
            assert!(!op.outputs.projector_open());
            assert!(
                !op.outputs.projector_showing(),
                "Single-screen rehearsal must fail closed"
            );
        }
        println!(
            "Browser publication, media range, timer, Scripture, port conflict, rehearsal and monitor guard checks passed."
        );
    }
}
