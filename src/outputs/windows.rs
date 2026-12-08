use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITOR_DEFAULTTONULL, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::Media::MediaFoundation::{
    IMFPMediaPlayer, IMFPMediaPlayerCallback, MFP_MEDIAPLAYER_STATE_EMPTY, MFP_OPTION_NONE,
    MFPCreateMediaPlayer,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EDD_GET_DEVICE_INTERFACE_NAME, FindWindowW, GetClientRect,
    GetWindowRect, IsWindowVisible, SW_HIDE, SW_SHOWNA, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
    WINDOW_STYLE, WINDOWPOS, WM_DISPLAYCHANGE, WM_NCDESTROY, WM_PAINT, WM_WINDOWPOSCHANGING,
    WS_CHILD, WS_CLIPSIBLINGS, WS_DISABLED,
};
use windows::core::{BOOL, PCWSTR, w};

const PROJECTOR_GUARD: usize = 1;
const VIDEO_CHILD: usize = 2;

#[derive(Clone)]
pub struct Monitor {
    pub id: String,
    pub label: String,
    pub(super) handle: HMONITOR,
    area: RECT,
}

pub fn monitors() -> Vec<Monitor> {
    let mut displays: Vec<Monitor> = Vec::new();
    // EnumDisplayMonitors calls collect_monitor synchronously with the supplied Vec pointer.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM((&mut displays as *mut Vec<Monitor>) as isize),
        );
    }
    displays.sort_by(|a, b| a.label.cmp(&b.label));
    displays
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    argument: LPARAM,
) -> BOOL {
    let Some(info) = monitor_info(monitor) else {
        return BOOL(1);
    };
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // szDevice is the null-terminated display adapter name in MONITORINFOEXW.
    unsafe {
        let _ = EnumDisplayDevicesW(
            PCWSTR(info.szDevice.as_ptr()),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        );
    }
    let device_id = utf16(&device.DeviceID);
    let device_name = utf16(&info.szDevice);
    let description = utf16(&device.DeviceString);
    let index = device_name.rsplit_once("DISPLAY").map(|(_, n)| n);
    let name = index.map_or_else(|| device_name.clone(), |n| format!("Display {n}"));
    let area = info.monitorInfo.rcMonitor;
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    // The native loop holds the exclusive borrow for this callback.
    let displays = unsafe { &mut *(argument.0 as *mut Vec<Monitor>) };
    displays.push(Monitor {
        id: if device_id.is_empty() {
            device_name
        } else {
            device_id
        },
        label: if description.is_empty() {
            format!("{name} ({width} × {height})")
        } else {
            format!("{name} · {description} ({width} × {height})")
        },
        handle: monitor,
        area,
    });
    BOOL(1)
}

fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // GetMonitorInfoW accepts MONITORINFOEXW when cbSize indicates that type.
    unsafe {
        GetMonitorInfoW(
            monitor,
            (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
        )
        .as_bool()
        .then_some(info)
    }
}

fn utf16(buffer: &[u16]) -> String {
    String::from_utf16_lossy(
        &buffer[..buffer
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(buffer.len())],
    )
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

pub(super) fn operator_window(cc: &eframe::CreationContext<'_>) -> Option<HWND> {
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

pub(super) fn window_monitor(window: HWND) -> Option<HMONITOR> {
    // The operator owns this HWND for the lifetime of the application.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    (!monitor.0.is_null()).then_some(monitor)
}

pub(super) fn find_projector(title: &str) -> Option<HWND> {
    let title = wide(OsStr::new(title));
    // The process ID forms part of the exact title, so another app's window cannot match it.
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok() }
}

pub(super) fn hide(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
    }
}

pub(super) fn target(window: HWND, monitor: &Monitor) -> Result<(), String> {
    let area = monitor.area;
    // This runs on the eframe UI thread, which also owns the projector window and its messages.
    unsafe {
        let mut data = 0;
        if GetWindowSubclass(window, Some(guard_window), PROJECTOR_GUARD, Some(&mut data)).as_bool()
        {
            let guard = data as *mut WindowGuard;
            if (*guard).monitor != monitor.handle || (*guard).area != area {
                hide(window);
                (*guard).monitor = monitor.handle;
                (*guard).area = area;
            }
        } else {
            let guard = Box::into_raw(Box::new(WindowGuard {
                monitor: monitor.handle,
                area,
            }));
            if !SetWindowSubclass(window, Some(guard_window), PROJECTOR_GUARD, guard as usize)
                .as_bool()
            {
                let _ = Box::from_raw(guard);
                return Err("Could not guard the projector window".into());
            }
        }
        let mut actual = RECT::default();
        if GetWindowRect(window, &mut actual).is_err() || actual != area {
            hide(window);
            SetWindowPos(
                window,
                None,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .map_err(|error| error.to_string())?;
        }
        let verified = GetWindowRect(window, &mut actual).is_ok()
            && actual == area
            && MonitorFromWindow(window, MONITOR_DEFAULTTONULL) == monitor.handle
            && monitor_info(monitor.handle).is_some_and(|info| info.monitorInfo.rcMonitor == area);
        if !verified {
            hide(window);
            return Err("Projector window could not be placed on the selected display".into());
        }
        if !IsWindowVisible(window).as_bool() {
            // A display-change message hides the window before the operator's next inventory poll.
            // Check its saved identity again before revealing content.
            let selected_is_present = monitors().into_iter().any(|display| {
                display.id == monitor.id && display.handle == monitor.handle && display.area == area
            });
            if !selected_is_present {
                return Err("Projector display disconnected".into());
            }
            let _ = ShowWindow(window, SW_SHOWNA);
        }
    }
    Ok(())
}

struct WindowGuard {
    monitor: HMONITOR,
    area: RECT,
}

unsafe extern "system" fn guard_window(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // SetWindowSubclass registers a live Box for this window; the NC-destroy message frees it.
    let guard = unsafe { &*(data as *const WindowGuard) };
    match message {
        WM_WINDOWPOSCHANGING => {
            let position = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
            let moves = !position.flags.contains(SWP_NOMOVE)
                && (position.x != guard.area.left || position.y != guard.area.top);
            let resizes = !position.flags.contains(SWP_NOSIZE)
                && (position.cx != guard.area.right - guard.area.left
                    || position.cy != guard.area.bottom - guard.area.top);
            let connected = monitor_info(guard.monitor)
                .is_some_and(|info| info.monitorInfo.rcMonitor == guard.area);
            if moves || resizes || !connected {
                position.flags &= !SWP_SHOWWINDOW;
                position.flags |= SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW;
            }
        }
        WM_DISPLAYCHANGE => hide(window),
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(window, Some(guard_window), id);
            let _ = Box::from_raw(data as *mut WindowGuard);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

struct Com;

impl Com {
    fn init() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct ChildWindow(HWND);

impl Drop for ChildWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

pub(super) struct VideoPlayer {
    player: IMFPMediaPlayer,
    child: ChildWindow,
    parent: HWND,
    _com: Com,
    rect: RECT,
    opened: Instant,
}

impl VideoPlayer {
    pub(super) fn start(parent: HWND, path: &Path, split: f32) -> Result<Self, String> {
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        if !path.is_file() {
            return Err("The video file is missing".into());
        }
        let path = wide(path.as_os_str());
        let com = Com::init().map_err(|error| error.to_string())?;
        let area = video_rect(parent, split).map_err(|error| error.to_string())?;
        // Reserve the lower part for egui overlays while an overlay is visible.
        let child = ChildWindow(
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("STATIC"),
                    PCWSTR::null(),
                    WS_CHILD | WS_CLIPSIBLINGS | WS_DISABLED | WINDOW_STYLE(0x04), // SS_BLACKRECT
                    0,
                    0,
                    area.right,
                    area.bottom,
                    Some(parent),
                    None,
                    None,
                    None,
                )
            }
            .map_err(|error| error.to_string())?,
        );
        let mut player = None;
        unsafe {
            MFPCreateMediaPlayer(
                PCWSTR(path.as_ptr()),
                true,
                MFP_OPTION_NONE,
                None::<&IMFPMediaPlayerCallback>,
                Some(child.0),
                Some(&mut player),
            )
        }
        .map_err(|error| format!("Windows could not open this MP4 ({error})"))?;
        let player = player.ok_or_else(|| "Windows did not create a media player".to_owned())?;
        let video = Self {
            player,
            child,
            parent,
            _com: com,
            rect: area,
            opened: Instant::now(),
        };
        unsafe {
            let data = Box::into_raw(Box::new(video.player.clone()));
            if !SetWindowSubclass(
                video.child.0,
                Some(video_window),
                VIDEO_CHILD,
                data as usize,
            )
            .as_bool()
            {
                let _ = Box::from_raw(data);
                return Err("Could not set up the native video surface".into());
            }
            let _ = ShowWindow(video.child.0, SW_SHOWNA);
        }
        Ok(video)
    }

    pub(super) fn resize(&mut self, parent: HWND, split: f32) -> Result<(), String> {
        if self.parent != parent {
            return Err("The projector window changed during video playback".into());
        }
        if self.opened.elapsed() > Duration::from_secs(5)
            && unsafe { self.player.GetState() }
                .is_ok_and(|state| state == MFP_MEDIAPLAYER_STATE_EMPTY)
        {
            return Err("Windows could not start playing this MP4".into());
        }
        let area = video_rect(parent, split).map_err(|error| error.to_string())?;
        if self.rect != area {
            unsafe {
                SetWindowPos(
                    self.child.0,
                    None,
                    0,
                    0,
                    area.right,
                    area.bottom,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .map_err(|error| error.to_string())?;
                let _ = self.player.UpdateVideo();
            }
            self.rect = area;
        }
        Ok(())
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.player.Shutdown();
        }
    }
}

fn video_rect(parent: HWND, split: f32) -> windows::core::Result<RECT> {
    let mut area = RECT::default();
    unsafe {
        GetClientRect(parent, &mut area)?;
    }
    area.bottom = (area.bottom as f32 * split) as i32;
    Ok(area)
}

unsafe extern "system" fn video_window(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    match message {
        WM_PAINT => {
            // The subclass owns an extra reference for painting until the child closes.
            let player = unsafe { &*(data as *const IMFPMediaPlayer) };
            unsafe {
                let _ = player.UpdateVideo();
            }
        }
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(window, Some(video_window), id);
            let _ = Box::from_raw(data as *mut IMFPMediaPlayer);
        },
        _ => {}
    }
    result
}
