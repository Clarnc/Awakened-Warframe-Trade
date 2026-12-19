use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HANDLE, HWND, POINT,
    RECT, WAIT_OBJECT_0,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetWindowDisplayAffinity, GetWindowRect, GetWindowTextW, IsWindowVisible,
    SetWindowDisplayAffinity, SetWindowPos, GA_ROOT, GA_ROOTOWNER, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

use super::{CapturedFrame, OcrLine, OcrResult, WindowFocusState};

/// Checks whether the given HWND, one of its child HWNDs, or an owned popup (such as a
/// WebView2 native `<select>` dropdown) currently holds foreground focus.
pub fn hwnd_focus_state(hwnd: isize) -> WindowFocusState {
    let target = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return WindowFocusState::Unfocused;
        }
        if fg == target {
            return WindowFocusState::FocusedSelf;
        }
        if GetAncestor(fg, GA_ROOT) == target || GetAncestor(fg, GA_ROOTOWNER) == target {
            return WindowFocusState::FocusedOwnedPopup;
        }
        WindowFocusState::Unfocused
    }
}

/// Toggles `WDA_EXCLUDEFROMCAPTURE` / `WDA_NONE` on a VISIBLE Tauri overlay / debug window.
/// Never calls `SetWindowDisplayAffinity` on a hidden window (on Windows 11, doing so on a hidden
/// transparent WebView2 HWND causes DWM to paint a stuck white rectangle on screen).
pub fn set_hwnd_exclude_from_capture(hwnd: isize, exclude: bool) -> Result<(), String> {
    let target = HWND(hwnd as *mut core::ffi::c_void);
    let desired = if exclude {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    unsafe {
        if !IsWindowVisible(target).as_bool() {
            return Ok(());
        }
        let mut current = 0u32;
        if GetWindowDisplayAffinity(target, &mut current).is_ok() && current == desired.0 {
            return Ok(());
        }
        SetWindowDisplayAffinity(target, desired)
            .map_err(|e| format!("SetWindowDisplayAffinity failed: {e}"))
    }
}

/// Returns true if the current OS foreground window belongs to a screenshot / region-capture tool
/// (ShareX, Windows Snipping Tool, Lightshot, Greenshot, Flameshot, Gyazo) so our overlay never
/// auto-hides or fights while the user is taking a screenshot.
pub fn is_screenshot_tool_foreground() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut title_buf = [0u16; 256];
        let title_len = GetWindowTextW(fg, &mut title_buf);
        let title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize]).to_lowercase()
        } else {
            String::new()
        };

        let mut class_buf = [0u16; 256];
        let class_len = GetClassNameW(fg, &mut class_buf);
        let class = if class_len > 0 {
            String::from_utf16_lossy(&class_buf[..class_len as usize]).to_lowercase()
        } else {
            String::new()
        };

        for kw in [
            "sharex",
            "region capture",
            "screenclipping",
            "snipping",
            "lightshot",
            "greenshot",
            "flameshot",
            "gyazo",
        ] {
            if title.contains(kw) || class.contains(kw) {
                return true;
            }
        }
        false
    }
}

/// On Windows, Warframe writes session logs to `%LOCALAPPDATA%\Warframe\EE.log`.
pub fn default_ee_log_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("Warframe").join("EE.log"))
}

pub fn cursor_position() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

/// Returns the physical monitor rectangle `(x, y, width, height)` containing `(px, py)` (or nearest).
pub fn monitor_rect_from_point(px: i32, py: i32) -> Option<(i32, i32, u32, u32)> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: px, y: py }, MONITOR_DEFAULTTONEAREST);
        if hmon.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut info).as_bool() {
            return None;
        }
        let r = info.rcMonitor;
        let w = (r.right - r.left).max(1) as u32;
        let h = (r.bottom - r.top).max(1) as u32;
        Some((r.left, r.top, w, h))
    }
}

/// Re-asserts `HWND_TOPMOST` Z-order on an overlay HWND without triggering duplicate
/// activation/focus messages (MUST be called on the UI main thread that owns the HWND).
pub fn bring_hwnd_topmost(hwnd: isize) {
    let target = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let _ = SetWindowPos(
            target,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Returns how many seconds have elapsed since the user's last mouse or keyboard input on Windows.
pub fn system_idle_seconds() -> Option<u64> {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii).as_bool() {
            let now_ms = GetTickCount();
            let idle_ms = now_ms.wrapping_sub(lii.dwTime);
            Some((idle_ms / 1000) as u64)
        } else {
            None
        }
    }
}

const RUN_REG_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0";
const RUN_VALUE_NAME: &str = "AwakenedWarframeTrade\0";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\AwakenedWarframeTrade_SingleInstance_v1\0";
const SINGLE_INSTANCE_WAKE_EVENT: &str = "Local\\AwakenedWarframeTrade_WakeMain_v1\0";

/// Owns the named Win32 Mutex + auto-reset Wake Event that guarantee only one instance of
/// Awakened Warframe Trade runs at a time and allow a second launch to restore the existing window.
pub struct SingleInstanceGuard {
    mutex_handle: isize,
    wake_event: isize,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if self.mutex_handle != 0 {
                let _ = CloseHandle(HANDLE(self.mutex_handle as *mut core::ffi::c_void));
            }
            if self.wake_event != 0 {
                let _ = CloseHandle(HANDLE(self.wake_event as *mut core::ffi::c_void));
            }
        }
    }
}

/// Attempts to claim the single-instance Win32 mutex.
/// - Returns `Some(guard)` if this is the primary instance.
/// - If another instance is already running, signals its wake event so it unhides/focuses
///   its Dashboard (even from the system tray) and returns `None` so this process exits immediately.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let mutex_name: Vec<u16> = SINGLE_INSTANCE_MUTEX.encode_utf16().collect();
    let event_name: Vec<u16> = SINGLE_INSTANCE_WAKE_EVENT.encode_utf16().collect();

    unsafe {
        let mutex = CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(mutex);
            if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_name.as_ptr())) {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
            }
            return None;
        }

        let wake = CreateEventW(None, false, false, PCWSTR(event_name.as_ptr()))
            .map(|h| h.0 as isize)
            .unwrap_or(0);

        Some(SingleInstanceGuard {
            mutex_handle: mutex.0 as isize,
            wake_event: wake,
        })
    }
}

impl SingleInstanceGuard {
    /// Spawns a zero-CPU listener thread that wakes up whenever a user launches a second copy
    /// of the executable and brings the existing Dashboard window to the front.
    pub fn spawn_wake_listener(&self, on_wake: impl Fn() + Send + 'static) {
        let ev_raw = self.wake_event;
        if ev_raw == 0 {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("awt-single-instance-wake".into())
            .spawn(move || {
                let handle = HANDLE(ev_raw as *mut core::ffi::c_void);
                loop {
                    let wait = unsafe { WaitForSingleObject(handle, INFINITE) };
                    if wait == WAIT_OBJECT_0 {
                        on_wake();
                    } else {
                        break;
                    }
                }
            });
    }
}

/// Checks whether the Windows HKCU `Run` autostart entry exists for Awakened Warframe Trade.
pub fn is_autostart_enabled() -> bool {
    let subkey: Vec<u16> = RUN_REG_SUBKEY.encode_utf16().collect();
    let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            None,
            None,
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

/// Enables or disables starting Awakened Warframe Trade automatically on Windows login
/// via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (passes `--autostart` so it
/// starts quietly in the system tray).
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    let subkey: Vec<u16> = RUN_REG_SUBKEY.encode_utf16().collect();
    let val_name: Vec<u16> = RUN_VALUE_NAME.encode_utf16().collect();
    unsafe {
        let mut hkey = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("Failed to open Windows Run registry key: {e}"))?;

        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to locate executable path: {e}"))?;
            let cmd = format!("\"{}\" --autostart\0", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), Some(0), REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| format!("Failed to write Windows autostart entry: {e}"))
        } else {
            let status = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            if status.is_ok() || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!(
                    "Failed to remove Windows autostart entry: {:?}",
                    status
                ))
            }
        };

        let _ = RegCloseKey(hkey);
        result
    }
}

/// Locates the visible Warframe game window rectangle `(x, y, width, height)` in physical screen
/// coordinates so Relic Reward OCR & overlay placement always target Warframe's monitor even if
/// the user's cursor drifted onto another monitor.
pub fn find_warframe_window_rect() -> Option<(i32, i32, u32, u32)> {
    let title: Vec<u16> = "Warframe\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok()?;
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w >= 640 && h >= 400 {
            Some((rect.left, rect.top, w as u32, h as u32))
        } else {
            None
        }
    }
}

/// Captures an exact physical screen rectangle `(x, y, width, height)` directly via Win32 GDI
/// `BitBlt` (~0.4–1.2ms for a small strip vs ~45ms for a full-monitor capture).
pub fn capture_screen_rect(x: i32, y: i32, width: u32, height: u32) -> Result<CapturedFrame, String> {
    if width == 0 || height == 0 {
        return Err("Empty capture rectangle".into());
    }
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("GetDC(NULL) failed".into());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.is_invalid() {
            let _ = ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleDC failed".into());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, width as i32, height as i32);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleBitmap failed".into());
        }
        let old = SelectObject(mem_dc, bmp.into());
        let blt_res = BitBlt(
            mem_dc,
            0,
            0,
            width as i32,
            height as i32,
            Some(screen_dc),
            x,
            y,
            SRCCOPY,
        );

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width as i32;
        bmi.bmiHeader.biHeight = -(height as i32); // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
        let scanlines = if blt_res.is_ok() {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut core::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        if blt_res.is_err() || scanlines == 0 {
            return Err("BitBlt / GetDIBits capture failed".into());
        }

        // Convert BGRA -> RGBA in place (force alpha = 255)
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        Ok(CapturedFrame {
            screen_x: x,
            screen_y: y,
            width,
            height,
            cursor_x: (width as f64) * 0.5,
            cursor_y: (height as f64) * 0.5,
            rgba: bgra,
        })
    }
}

struct WordBox {
    text: String,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

/// Rotates a WinRT OCR box back from the engine's rotated `TextAngle` plane into captured pixels
/// (critical for Warframe's 3D-tilted hovered mod cards — ported from RivenLens `windows_ocr.py`).
fn unrotate_box(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    img_w: f64,
    img_h: f64,
    angle_rad: f64,
) -> (f64, f64, f64, f64) {
    if angle_rad.abs() < 1e-4 {
        return (x, y, x + w, y + h);
    }
    let cx = img_w / 2.0;
    let cy = img_h / 2.0;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();

    let mut min_x = f64::MAX;
    let mut max_x = f64::MIN;
    let mut min_y = f64::MAX;
    let mut max_y = f64::MIN;

    for px in [x, x + w] {
        for py in [y, y + h] {
            let rx = cx + (px - cx) * cos_a - (py - cy) * sin_a;
            let ry = cy + (px - cx) * sin_a + (py - cy) * cos_a;
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }
    }
    (min_x, min_y, max_x, max_y)
}

fn finalize_segment(words: &[WordBox], cursor_x: f64, cursor_y: f64) -> Option<OcrLine> {
    if words.is_empty() {
        return None;
    }
    let text = words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    if text.is_empty() {
        return None;
    }

    let min_x = words.iter().map(|w| w.min_x).fold(f64::MAX, f64::min);
    let max_x = words.iter().map(|w| w.max_x).fold(f64::MIN, f64::max);
    let min_y = words.iter().map(|w| w.min_y).fold(f64::MAX, f64::min);
    let max_y = words.iter().map(|w| w.max_y).fold(f64::MIN, f64::max);

    let center_x = (min_x + max_x) / 2.0;
    let center_y = (min_y + max_y) / 2.0;

    let clamped_x = cursor_x.clamp(min_x, max_x);
    let clamped_y = cursor_y.clamp(min_y, max_y);
    let distance_px = (cursor_x - clamped_x).hypot(cursor_y - clamped_y);

    Some(OcrLine {
        text,
        distance_px,
        min_x,
        max_x,
        min_y,
        max_y,
        center_x,
        center_y,
    })
}

/// Hardware-accelerated WinRT OCR (`Windows.Media.Ocr`) using native `Bgra8` buffers,
/// `TextAngle` bounding-box un-rotation, and horizontal word-gap splitting across card borders.
pub fn recognize_text(frame: &CapturedFrame) -> Result<OcrResult, String> {
    // Convert RGBA8 -> WinRT's native BGRA8 layout
    let mut bgra = Vec::with_capacity(frame.rgba.len());
    for px in frame.rgba.chunks_exact(4) {
        bgra.push(px[2]);
        bgra.push(px[1]);
        bgra.push(px[0]);
        bgra.push(px[3]);
    }

    let writer = DataWriter::new().map_err(|e| format!("DataWriter init failed: {e}"))?;
    writer
        .WriteBytes(&bgra)
        .map_err(|e| format!("DataWriter write failed: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("DataWriter detach failed: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        frame.width as i32,
        frame.height as i32,
    )
    .map_err(|e| format!("SoftwareBitmap creation failed: {e}"))?;

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("Windows OCR engine unavailable: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("OCR RecognizeAsync start failed: {e}"))?
        .join()
        .map_err(|e| format!("OCR RecognizeAsync failed: {e}"))?;

    let angle_deg = result
        .TextAngle()
        .ok()
        .and_then(|opt| opt.Value().ok())
        .unwrap_or(0.0);
    let angle_rad = angle_deg.to_radians();

    let raw_text = result
        .Text()
        .map_err(|e| format!("OCR text read failed: {e}"))?
        .to_string_lossy();

    let img_w = frame.width as f64;
    let img_h = frame.height as f64;

    let mut lines = Vec::new();
    if let Ok(ocr_lines) = result.Lines() {
        let count = ocr_lines.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(line) = ocr_lines.GetAt(i) else {
                continue;
            };

            let mut word_boxes: Vec<WordBox> = Vec::new();
            if let Ok(words) = line.Words() {
                let w_count = words.Size().unwrap_or(0);
                for wi in 0..w_count {
                    if let Ok(word) = words.GetAt(wi) {
                        if let (Ok(wt), Ok(rect)) = (word.Text(), word.BoundingRect()) {
                            let s = wt.to_string_lossy().trim().to_string();
                            if !s.is_empty() {
                                let (min_x, min_y, max_x, max_y) = unrotate_box(
                                    rect.X as f64,
                                    rect.Y as f64,
                                    rect.Width as f64,
                                    rect.Height as f64,
                                    img_w,
                                    img_h,
                                    angle_rad,
                                );
                                word_boxes.push(WordBox {
                                    text: s,
                                    min_x,
                                    max_x,
                                    min_y,
                                    max_y,
                                });
                            }
                        }
                    }
                }
            }

            if word_boxes.is_empty() {
                continue;
            }

            word_boxes.sort_by(|a, b| {
                a.min_x
                    .partial_cmp(&b.min_x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            let mut current: Vec<WordBox> = Vec::new();
            for wb in word_boxes {
                if let Some(prev) = current.last() {
                    let gap = wb.min_x - prev.max_x;
                    let word_h = (prev.max_y - prev.min_y).max(12.0);
                    let split_threshold = (word_h * 1.65).clamp(24.0, 44.0);
                    if gap > split_threshold {
                        if let Some(seg) = finalize_segment(&current, frame.cursor_x, frame.cursor_y)
                        {
                            lines.push(seg);
                        }
                        current.clear();
                    }
                }
                current.push(wb);
            }
            if let Some(seg) = finalize_segment(&current, frame.cursor_x, frame.cursor_y) {
                lines.push(seg);
            }
        }
    }

    Ok(OcrResult {
        raw_text,
        lines,
        cursor_x: frame.cursor_x,
        cursor_y: frame.cursor_y,
    })
}
