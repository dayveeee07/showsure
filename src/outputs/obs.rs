use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Serialize;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use crate::core::{Content, Cue, Layout};

const PAGE: &str = include_str!("obs.html");
const SCRIPT: &str = include_str!("obs.js");
const CSS: &str = include_str!("obs.css");
const POLL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Default, Clone)]
pub(super) struct Snapshot {
    state: State,
    media: Option<(String, PathBuf, &'static str)>,
}

#[derive(Default, Clone, Serialize)]
struct State {
    fullscreen: bool,
    cue: Option<Slide>,
    overlay: Option<Overlay>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Slide {
    Text {
        text: String,
        reference: Option<String>,
    },
    Countdown {
        deadline_ms: u64,
    },
    Image {
        url: String,
    },
    Video {
        url: String,
        started_ms: u64,
    },
}

#[derive(Clone, Serialize)]
struct Overlay {
    text: String,
    subtitle: String,
}

impl Snapshot {
    pub(super) fn from_live(
        cue: Option<&Cue>,
        overlay: Option<&Cue>,
        layout: Layout,
        cleared: bool,
        started_ms: u64,
        media_key: &str,
    ) -> Self {
        let fullscreen = layout == Layout::Fullscreen;
        let mut snapshot = Self::default();
        snapshot.state.fullscreen = fullscreen;
        if cleared {
            return snapshot;
        }

        snapshot.state.cue = match cue.map(|cue| &cue.content) {
            Some(Content::Text { text, reference }) => Some(Slide::Text {
                text: text.clone(),
                reference: reference.clone(),
            }),
            Some(Content::Countdown { seconds }) => Some(Slide::Countdown {
                deadline_ms: started_ms.saturating_add(u64::from(*seconds) * 1000),
            }),
            Some(Content::Image { path }) if fullscreen => image_type(path).map(|content_type| {
                snapshot.media = Some((media_key.to_owned(), path.clone(), content_type));
                Slide::Image {
                    url: format!("/media/{media_key}"),
                }
            }),
            Some(Content::Video { path }) if fullscreen => {
                snapshot.media = Some((media_key.to_owned(), path.clone(), "video/mp4"));
                Some(Slide::Video {
                    url: format!("/media/{media_key}"),
                    started_ms,
                })
            }
            _ => None,
        };
        if let Some(Content::Overlay { text, subtitle }) = overlay.map(|cue| &cue.content) {
            snapshot.state.overlay = Some(Overlay {
                text: text.clone(),
                subtitle: subtitle.clone(),
            });
        }
        snapshot
    }
}

fn image_type(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

pub(super) struct ObsServer {
    port: u16,
    snapshot: Arc<RwLock<Snapshot>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ObsServer {
    pub(super) fn start(port: u16) -> Result<Self, String> {
        Self::from_listener(
            TcpListener::bind(("127.0.0.1", port)).map_err(|error| error.to_string())?,
        )
    }

    pub(super) fn from_listener(listener: TcpListener) -> Result<Self, String> {
        let server = Server::from_listener(listener, None).map_err(|error| error.to_string())?;
        let port = server
            .server_addr()
            .to_ip()
            .ok_or_else(|| "OBS source has no IPv4 address".to_owned())?
            .port();
        let snapshot = Arc::new(RwLock::new(Snapshot::default()));
        let running = Arc::new(AtomicBool::new(true));
        let source = Arc::clone(&snapshot);
        let enabled = Arc::clone(&running);
        let authority = format!("127.0.0.1:{port}");
        let thread = thread::Builder::new()
            .name("showsure-obs".to_owned())
            .spawn(move || {
                while enabled.load(Ordering::Relaxed) {
                    match server.recv_timeout(POLL_INTERVAL) {
                        Ok(Some(request)) => respond(request, &source, &authority),
                        Ok(None) => continue,
                        Err(_) => break,
                    }
                }
                enabled.store(false, Ordering::Relaxed);
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            port,
            snapshot,
            running,
            thread: Some(thread),
        })
    }

    pub(super) fn publish(&self, snapshot: Snapshot) {
        if let Ok(mut state) = self.snapshot.write() {
            *state = snapshot;
        }
    }

    pub(super) fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    pub(super) fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
}

impl Drop for ObsServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("HTTP header is valid")
}

fn headers(content_type: &str) -> Vec<Header> {
    vec![
        header("Content-Type", content_type),
        header("Cache-Control", "no-store"),
        header("X-Content-Type-Options", "nosniff"),
        header("Cross-Origin-Resource-Policy", "same-origin"),
    ]
}

fn send_text(request: Request, data: impl Into<Vec<u8>>, content_type: &str) {
    let mut headers = headers(content_type);
    headers.push(header(
        "Content-Security-Policy",
        "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
    ));
    let data = data.into();
    let length = data.len();
    let _ = request.respond(Response::new(
        StatusCode(200),
        headers,
        std::io::Cursor::new(data),
        Some(length),
        None,
    ));
}

fn respond(request: Request, source: &RwLock<Snapshot>, authority: &str) {
    let expected_host = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("Host") && header.value.as_str() == authority);
    if !expected_host {
        let _ = request.respond(Response::empty(403));
        return;
    }
    if !matches!(request.method(), Method::Get | Method::Head) {
        let _ = request.respond(Response::empty(405).with_header(header("Allow", "GET, HEAD")));
        return;
    }
    match request.url() {
        "/" => send_text(request, PAGE, "text/html; charset=utf-8"),
        "/obs.js" => send_text(request, SCRIPT, "text/javascript; charset=utf-8"),
        "/obs.css" => send_text(request, CSS, "text/css; charset=utf-8"),
        "/state" => {
            let state = source.read().ok().map(|state| state.state.clone());
            let data = serde_json::to_vec(&state.unwrap_or_default()).unwrap_or_default();
            send_text(request, data, "application/json; charset=utf-8");
        }
        path if path.starts_with("/media/") => {
            let media = source.read().ok().and_then(|snapshot| {
                snapshot
                    .media
                    .as_ref()
                    .filter(|(key, _, _)| path.strip_prefix("/media/") == Some(key))
                    .cloned()
            });
            if let Some((_, path, mime)) = media {
                // A long file transfer must not block lyric and clear requests.
                let _ = thread::Builder::new()
                    .name("showsure-obs-media".to_owned())
                    .spawn(move || send_media(request, &path, mime));
            } else {
                let _ = request.respond(Response::empty(404));
            }
        }
        _ => {
            let _ = request.respond(Response::empty(404));
        }
    }
}

fn send_media(request: Request, path: &Path, mime: &str) {
    let Ok(mut file) = File::open(path) else {
        let _ = request.respond(Response::empty(404));
        return;
    };
    let Ok(metadata) = file.metadata() else {
        let _ = request.respond(Response::empty(404));
        return;
    };
    let length = metadata.len();
    let mut headers = headers(mime);
    headers.push(header("Accept-Ranges", "bytes"));
    let mut response_code = 200;
    let mut bytes_to_send = length;
    if let Some(range) = request
        .headers()
        .iter()
        .find(|header| header.field.equiv("Range"))
    {
        let Some((start, end)) = byte_range(range.value.as_str(), length) else {
            let _ = request.respond(
                Response::empty(416)
                    .with_header(header("Content-Range", &format!("bytes */{length}"))),
            );
            return;
        };
        if file.seek(SeekFrom::Start(start)).is_err() {
            let _ = request.respond(Response::empty(500));
            return;
        }
        bytes_to_send = end - start + 1;
        response_code = 206;
        headers.push(header(
            "Content-Range",
            &format!("bytes {start}-{end}/{length}"),
        ));
    }
    let response = Response::new(
        StatusCode(response_code),
        headers,
        file.take(bytes_to_send),
        usize::try_from(bytes_to_send).ok(),
        None,
    )
    .with_chunked_threshold(usize::MAX);
    let _ = request.respond(response);
}

fn byte_range(range: &str, length: u64) -> Option<(u64, u64)> {
    let last = length.checked_sub(1)?;
    let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix = end.parse::<u64>().ok()?;
        return (suffix > 0).then_some((length.saturating_sub(suffix), last));
    }
    let start = start.parse::<u64>().ok()?;
    let end = if end.is_empty() {
        last
    } else {
        end.parse::<u64>().ok()?.min(last)
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;

    fn get(server: &ObsServer, path: &str, headers: &str) -> String {
        let mut client = TcpStream::connect(("127.0.0.1", server.port)).expect("connected");
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(
            client,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n{headers}\r\n",
            server.port
        )
        .unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn transparent_source_serves_live_state_and_independent_clear() {
        let server = ObsServer::start(0).unwrap();
        assert!(get(&server, "/", "").contains("/obs.css"));
        assert!(get(&server, "/obs.css", "").contains("background: transparent"));
        assert!(get(&server, "/state", "").contains("\"cue\":null"));
        let live = Cue::new(
            "Verse 1",
            Content::Text {
                text: "A live song".to_owned(),
                reference: None,
            },
        );
        server.publish(Snapshot::from_live(
            Some(&live),
            None,
            Layout::LowerThird,
            false,
            0,
            "sample",
        ));
        assert!(get(&server, "/state", "").contains("A live song"));
        server.publish(Snapshot::from_live(
            Some(&live),
            None,
            Layout::LowerThird,
            true,
            0,
            "sample",
        ));
        assert!(get(&server, "/state", "").contains("\"cue\":null"));
        assert!(get(&server, "/media/unknown", "").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn mp4_ranges_and_invalid_ranges() {
        assert_eq!(byte_range("bytes=2-5", 20), Some((2, 5)));
        assert_eq!(byte_range("bytes=10-", 20), Some((10, 19)));
        assert_eq!(byte_range("bytes=-5", 20), Some((15, 19)));
        assert_eq!(byte_range("bytes=0-99", 20), Some((0, 19)));
        assert_eq!(byte_range("bytes=20-", 20), None);
        assert_eq!(byte_range("bytes=2-4,6-8", 20), None);
        assert_eq!(byte_range("bytes=-1", 0), None);
        let server = ObsServer::start(0).unwrap();
        let path = std::env::temp_dir().join(format!("showsure-test-{}.mp4", server.port));
        std::fs::write(&path, "0123456789").unwrap();
        let live = Cue::new("Video", Content::Video { path: path.clone() });
        server.publish(Snapshot::from_live(
            Some(&live),
            None,
            Layout::Fullscreen,
            false,
            0,
            "sample",
        ));
        let response = get(&server, "/media/sample", "Range: bytes=2-5\r\n");
        assert!(response.starts_with("HTTP/1.1 206"));
        assert!(response.contains("Content-Range: bytes 2-5/10"));
        assert!(response.ends_with("2345"));
        assert!(get(&server, "/media/sample", "Range: bytes=55-\r\n").starts_with("HTTP/1.1 416"));
        std::fs::remove_file(path).unwrap();
    }
}
