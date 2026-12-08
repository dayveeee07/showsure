use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, PCWSTR, w};

use crate::core::Item;

pub const SOURCE: &str = "https://openhymnal.org/alllyrics.html";
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub enum Catalog {
    #[default]
    Idle,
    Loading(Receiver<Result<Vec<Hymn>, String>>),
    Ready(Vec<Hymn>),
    Failed(String),
}

impl Catalog {
    pub fn load(&mut self) {
        if !matches!(self, Self::Idle | Self::Failed(_)) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        *self = match std::thread::Builder::new()
            .name("showsure-hymnal".into())
            .spawn(move || {
                let result = fetch().and_then(|bytes| {
                    let html = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
                    parse(html)
                });
                let _ = sender.send(result);
            }) {
            Ok(_) => Self::Loading(receiver),
            Err(error) => Self::Failed(error.to_string()),
        };
    }

    pub fn poll(&mut self) {
        if let Self::Loading(receiver) = self {
            match receiver.try_recv() {
                Ok(Ok(hymns)) => *self = Self::Ready(hymns),
                Ok(Err(error)) => *self = Self::Failed(error),
                Err(TryRecvError::Disconnected) => {
                    *self = Self::Failed("Download ended unexpectedly.".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

pub struct Hymn {
    pub title: String,
    pub credits: String,
    lyrics: String,
}

impl Hymn {
    pub fn matches(&self, query: &str) -> bool {
        self.title.to_lowercase().contains(query) || self.credits.to_lowercase().contains(query)
    }

    pub fn to_item(&self) -> Item {
        Item::song(
            &self.title,
            format!(
                "{}\n\nAuthor: {}\nCopyright: Public domain · Open Hymnal Project",
                self.lyrics, self.credits
            ),
        )
    }
}

fn parse(html: &str) -> Result<Vec<Hymn>, String> {
    // The publisher's lyrics-only export uses one heading and one paragraph per verse.
    let (_, entries) = html
        .split_once("<h2>All Lyrics</h2>")
        .ok_or("The Open Hymnal catalog format has changed.")?;
    let hymns: Vec<_> = entries
        .split("<h3>")
        .skip(1)
        .filter_map(parse_hymn)
        .collect();
    if hymns.is_empty() {
        return Err("No public-domain hymns were available in the catalog.".into());
    }
    Ok(hymns)
}

fn parse_hymn(entry: &str) -> Option<Hymn> {
    let (title, content) = entry.split_once("</h3>")?;
    let (verses, details) = content.split_once("<p><i>")?;
    let (details, _) = details.split_once("</i></p>")?;
    let mut lines = details.split("<br/>").map(str::trim);
    let credits = lines.next()?.strip_prefix("Words: ")?;
    // The generic rights line covers the whole edition. Skip partial or restricted notices.
    if !lines.any(|line| {
        line.strip_prefix("copyright: public domain.")
            .is_some_and(|detail| {
                detail
                    .trim_start()
                    .starts_with("This score is a part of the Open Hymnal Project,")
            })
    }) {
        return None;
    }

    let paragraphs: Vec<_> = verses
        .split("<p>")
        .skip(1)
        .filter_map(|paragraph| {
            let (verse, _) = paragraph.split_once("</p>")?;
            let verse = verse.trim();
            let verse = verse.split_once(". ").map_or(verse, |(number, rest)| {
                if number.bytes().all(|byte| byte.is_ascii_digit()) {
                    rest.trim_start()
                } else {
                    verse
                }
            });
            (!verse.is_empty()).then(|| {
                verse
                    .split("<br/>")
                    .map(|line| {
                        decode_entities(&line.split_whitespace().collect::<Vec<_>>().join(" "))
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
        })
        .collect();
    if paragraphs.is_empty() {
        return None;
    }
    Some(Hymn {
        title: decode_entities(title.trim()),
        credits: decode_entities(credits),
        lyrics: paragraphs.join("\n\n"),
    })
}

fn decode_entities(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut parts = value.split('&');
    result.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let decoded = part.split_once(';').and_then(|(entity, tail)| {
            let character = match entity {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "mdash" => '—',
                "Delta" => 'Δ',
                _ => {
                    let code = entity.strip_prefix('#')?;
                    let number = if let Some(hex) = code.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(hex, 16).ok()?
                    } else {
                        code.parse().ok()?
                    };
                    char::from_u32(number)?
                }
            };
            Some((character, tail))
        });
        if let Some((character, tail)) = decoded {
            result.push(character);
            result.push_str(tail);
        } else {
            result.push('&');
            result.push_str(part);
        }
    }
    result
}

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(raw: *mut c_void) -> windows::core::Result<Self> {
        if raw.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        // This wrapper owns the live WinHTTP handle.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn fetch() -> Result<Vec<u8>, String> {
    download().map_err(|error| format!("Could not load the Open Hymnal catalog. {error}"))
}

fn download() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    let started = Instant::now();
    // All handles stay on this worker. Each buffer stays valid for its synchronous call.
    unsafe {
        let session = HttpHandle::new(WinHttpOpen(
            w!("ShowSure/0.2"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 6000)?;
        let connection = HttpHandle::new(WinHttpConnect(session.0, w!("openhymnal.org"), 443, 0))?;
        let request = HttpHandle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/alllyrics.html"),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let redirect_policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect_policy),
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut status: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Err(format!("The catalog returned HTTP {status}.").into());
        }

        let mut buffer = [0u8; 16 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                return Ok(bytes);
            }
            if bytes.len() + read as usize > MAX_BYTES
                || started.elapsed() > Duration::from_secs(20)
            {
                return Err("The catalog exceeded the download limit.".into());
            }
            bytes.extend_from_slice(&buffer[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_catalog_verses_only_when_the_publisher_lists_the_whole_hymn_as_public_domain() {
        let html = "<h2>All Lyrics</h2><h3>Test &amp; Sing</h3><p>1. First line<br/>Second line</p><p>2. Third line</p><p><i>Words: A. Writer<br/>Music: B. Writer<br/>copyright: public domain.  This score is a part of the Open Hymnal Project, 2026 Revision.</i></p><hr/><h3>Restricted</h3><p>Something else</p><p><i>Words: C. Writer<br/>copyright: music and setting public domain. All other rights reserved.</i></p>";
        let hymns = parse(html).unwrap();
        assert_eq!(hymns.len(), 1);
        let item = hymns[0].to_item();
        assert_eq!(item.title, "Test & Sing");
        assert_eq!(item.cues.len(), 2);
        assert!(
            item.credits
                .iter()
                .any(|line| line.contains("Open Hymnal Project"))
        );
    }

    #[test]
    #[ignore = "Requires access to the public internet"]
    fn fetches_the_open_hymnal_from_its_publisher() {
        let bytes = fetch().unwrap();
        let hymns = parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert!(hymns.len() > 100);
        let hymn = hymns
            .iter()
            .find(|entry| entry.matches("amazing grace"))
            .unwrap();
        assert!(hymn.to_item().cues.len() > 1);
        println!(
            "Imported test hymn from {} eligible catalog entries",
            hymns.len()
        );
    }
}
