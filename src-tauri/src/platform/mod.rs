use std::path::PathBuf;
use xcap::Monitor;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

/// Screen coordinates in physical pixels for targeted OCR capture.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    /// Physical screen top-left X of this captured crop.
    pub screen_x: i32,
    /// Physical screen top-left Y of this captured crop.
    pub screen_y: i32,
    pub width: u32,
    pub height: u32,
    /// Cursor position inside this cropped frame (in pixels), used to rank OCR lines by proximity.
    pub cursor_x: f64,
    pub cursor_y: f64,
    /// Raw RGBA8 pixel buffer kept in Rust memory (never sent raw over IPC).
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrLine {
    pub text: String,
    /// Euclidean pixel distance from the line's bounding box to the mouse cursor.
    pub distance_px: f64,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub center_x: f64,
    pub center_y: f64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub raw_text: String,
    pub lines: Vec<OcrLine>,
    pub cursor_x: f64,
    pub cursor_y: f64,
}

/// Resolves the default Warframe `EE.log` path on Windows or Linux (Steam Proton).
pub fn default_ee_log_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        windows::default_ee_log_path()
    }
    #[cfg(target_os = "linux")]
    {
        linux::default_ee_log_path()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Returns the current global cursor position in physical screen coordinates.
pub fn cursor_position() -> Option<(i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        windows::cursor_position()
    }
    #[cfg(target_os = "linux")]
    {
        linux::cursor_position()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Captures a tight rectangular region centered around the current cursor.
/// Uses sub-millisecond Win32 GDI `BitBlt` on Windows (immune to DXGI/fullscreen Alt+Tab stalls)
/// with cross-platform `xcap` fallback on Linux or if GDI fails.
pub fn capture_around_cursor(
    width: u32,
    height: u32,
) -> Result<(CapturedFrame, (i32, i32)), String> {
    let cursor = cursor_position();

    #[cfg(target_os = "windows")]
    if let Some((cx, cy)) = cursor {
        if let Some((mon_x, mon_y, mon_w, mon_h)) = windows::monitor_rect_from_point(cx, cy) {
            let cap_w = width.min(mon_w);
            let cap_h = height.min(mon_h);
            let local_cx = (cx - mon_x).max(0) as u32;
            let local_cy = (cy - mon_y).max(0) as u32;
            let rx = local_cx
                .saturating_sub(cap_w / 2)
                .min(mon_w.saturating_sub(cap_w));
            let ry = local_cy
                .saturating_sub(cap_h / 2)
                .min(mon_h.saturating_sub(cap_h));
            let abs_x = mon_x + rx as i32;
            let abs_y = mon_y + ry as i32;
            if let Ok(mut frame) = windows::capture_screen_rect(abs_x, abs_y, cap_w, cap_h) {
                frame.cursor_x = (local_cx.saturating_sub(rx)) as f64;
                frame.cursor_y = (local_cy.saturating_sub(ry)) as f64;
                return Ok((frame, (cx, cy)));
            }
        }
    }

    let monitor = if let Some((cx, cy)) = cursor {
        Monitor::from_point(cx, cy).or_else(|_| {
            Monitor::all()
                .and_then(|mut m| m.drain(..1).next().ok_or(xcap::XCapError::new("No monitors")))
        })
    } else {
        Monitor::all()
            .and_then(|mut m| m.drain(..1).next().ok_or(xcap::XCapError::new("No monitors")))
    }
    .map_err(|e| format!("Failed to locate monitor: {e}"))?;

    let mon_x = monitor.x().map_err(|e| e.to_string())?;
    let mon_y = monitor.y().map_err(|e| e.to_string())?;
    let mon_w = monitor.width().map_err(|e| e.to_string())?;
    let mon_h = monitor.height().map_err(|e| e.to_string())?;

    let (cx, cy) = cursor.unwrap_or((mon_x + (mon_w / 2) as i32, mon_y + (mon_h / 2) as i32));
    let cap_w = width.min(mon_w);
    let cap_h = height.min(mon_h);

    let local_cx = (cx - mon_x).max(0) as u32;
    let local_cy = (cy - mon_y).max(0) as u32;

    let rx = local_cx
        .saturating_sub(cap_w / 2)
        .min(mon_w.saturating_sub(cap_w));
    let ry = local_cy
        .saturating_sub(cap_h / 2)
        .min(mon_h.saturating_sub(cap_h));

    let full_img = monitor
        .capture_image()
        .map_err(|e| format!("Screen capture failed: {e}"))?;

    let full_w = full_img.width();
    let full_h = full_img.height();
    let crop_w = cap_w.min(full_w.saturating_sub(rx));
    let crop_h = cap_h.min(full_h.saturating_sub(ry));
    let raw_full = full_img.into_raw();

    // Fast row-by-row memcpy crop in Rust memory
    let mut cropped = Vec::with_capacity((crop_w * crop_h * 4) as usize);
    let full_stride = (full_w * 4) as usize;
    let row_bytes = (crop_w * 4) as usize;
    let x_offset = (rx * 4) as usize;

    for row in ry..(ry + crop_h) {
        let start = (row as usize) * full_stride + x_offset;
        let end = start + row_bytes;
        if end <= raw_full.len() {
            cropped.extend_from_slice(&raw_full[start..end]);
        }
    }

    let cursor_x = (local_cx.saturating_sub(rx)) as f64;
    let cursor_y = (local_cy.saturating_sub(ry)) as f64;

    let frame = CapturedFrame {
        screen_x: mon_x + rx as i32,
        screen_y: mon_y + ry as i32,
        width: crop_w,
        height: crop_h,
        cursor_x,
        cursor_y,
        rgba: cropped,
    };
    Ok((frame, (cx, cy)))
}

/// Returns the visible Warframe window rectangle `(x, y, width, height)` on Windows (or `None`).
pub fn warframe_window_rect() -> Option<(i32, i32, u32, u32)> {
    #[cfg(target_os = "windows")]
    {
        windows::find_warframe_window_rect()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Captures ONLY the tiny top-left `VOID FISSURE / REWARDS` header strip (`x: 3%..29%, y: 0.5%..7%`)
/// of Warframe's window via fast Win32 GDI `BitBlt` (~0.4ms) for low-latency visual detection
/// that bypasses Warframe's 4KB `EE.log` write buffering!
pub fn capture_warframe_header_strip() -> Result<Option<CapturedFrame>, String> {
    #[cfg(target_os = "windows")]
    {
        let Some((wx, wy, ww, wh)) = windows::find_warframe_window_rect() else {
            return Ok(None);
        };
        let rx = wx + ((ww as f64) * 0.03).round() as i32;
        let ry = wy + ((wh as f64) * 0.005).round() as i32;
        let cw = (((ww as f64) * 0.26).round() as u32).max(160);
        let ch = (((wh as f64) * 0.068).round() as u32).max(36);
        let frame = windows::capture_screen_rect(rx, ry, cw, ch)?;
        Ok(Some(frame))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(None)
    }
}

/// Captures the tight centered Relic Reward text band (`x: 24%..76%`, `y: 34%..52%`) of Warframe's
/// game window (or active monitor fallback) where Warframe renders the 1–4 Prime part names.
/// Uses sub-millisecond Win32 GDI `BitBlt` on Windows and `xcap` on Linux.
/// Returns `(CapturedFrame, (target_x, target_y, target_w, target_h))`.
pub fn capture_relic_reward_band() -> Result<(CapturedFrame, (i32, i32, u32, u32)), String> {
    #[cfg(target_os = "windows")]
    {
        if let Some((wx, wy, ww, wh)) = windows::find_warframe_window_rect() {
            let rx = wx + ((ww as f64) * 0.24).round() as i32;
            let ry = wy + ((wh as f64) * 0.34).round() as i32;
            let cw = (((ww as f64) * 0.52).round() as u32).max(200);
            let ch = (((wh as f64) * 0.18).round() as u32).max(80);
            if let Ok(frame) = windows::capture_screen_rect(rx, ry, cw, ch) {
                return Ok((frame, (wx, wy, ww, wh)));
            }
        }
    }

    let anchor_point = cursor_position();

    let monitor = if let Some((cx, cy)) = anchor_point {
        Monitor::from_point(cx, cy).or_else(|_| {
            Monitor::all()
                .and_then(|mut m| m.drain(..1).next().ok_or(xcap::XCapError::new("No monitors")))
        })
    } else {
        Monitor::all()
            .and_then(|mut m| m.drain(..1).next().ok_or(xcap::XCapError::new("No monitors")))
    }
    .map_err(|e| format!("Failed to locate monitor: {e}"))?;

    let mon_x = monitor.x().map_err(|e| e.to_string())?;
    let mon_y = monitor.y().map_err(|e| e.to_string())?;
    let mon_w = monitor.width().map_err(|e| e.to_string())?;
    let mon_h = monitor.height().map_err(|e| e.to_string())?;

    let full_img = monitor
        .capture_image()
        .map_err(|e| format!("Relic screen capture failed: {e}"))?;

    let full_w = full_img.width();
    let full_h = full_img.height();

    let rx = ((full_w as f64) * 0.24).round() as u32;
    let ry = ((full_h as f64) * 0.34).round() as u32;
    let crop_w = (((full_w as f64) * 0.52).round() as u32).min(full_w.saturating_sub(rx));
    let crop_h = (((full_h as f64) * 0.18).round() as u32).min(full_h.saturating_sub(ry));
    let raw_full = full_img.into_raw();

    let mut cropped = Vec::with_capacity((crop_w * crop_h * 4) as usize);
    let full_stride = (full_w * 4) as usize;
    let row_bytes = (crop_w * 4) as usize;
    let x_offset = (rx * 4) as usize;

    for row in ry..(ry + crop_h) {
        let start = (row as usize) * full_stride + x_offset;
        let end = start + row_bytes;
        if end <= raw_full.len() {
            cropped.extend_from_slice(&raw_full[start..end]);
        }
    }

    let frame = CapturedFrame {
        screen_x: mon_x + rx as i32,
        screen_y: mon_y + ry as i32,
        width: crop_w,
        height: crop_h,
        cursor_x: (crop_w as f64) / 2.0,
        cursor_y: (crop_h as f64) / 2.0,
        rgba: cropped,
    };
    Ok((frame, (mon_x, mon_y, mon_w, mon_h)))
}

/// Rescales an `OcrResult`'s boxes & cursor cleanly back to 1x captured screen coordinates.
pub fn rescale_ocr_result(res: &mut OcrResult, scale_x: f64, scale_y: f64) {
    if (scale_x - 1.0).abs() <= 1e-4 && (scale_y - 1.0).abs() <= 1e-4 {
        return;
    }
    res.cursor_x /= scale_x;
    res.cursor_y /= scale_y;
    for line in &mut res.lines {
        line.min_x /= scale_x;
        line.max_x /= scale_x;
        line.min_y /= scale_y;
        line.max_y /= scale_y;
        line.center_x /= scale_x;
        line.center_y /= scale_y;
        let clamped_x = res.cursor_x.clamp(line.min_x, line.max_x);
        let clamped_y = res.cursor_y.clamp(line.min_y, line.max_y);
        line.distance_px = (res.cursor_x - clamped_x).hypot(res.cursor_y - clamped_y);
    }
}

/// Focus classification for the overlay window so native child/owned popups (like `<select>`
/// dropdowns in WebView2) don't trigger premature auto-close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFocusState {
    FocusedSelf,
    FocusedOwnedPopup,
    Unfocused,
}

/// Returns whether a Tauri window (or an owned popup menu belonging to it) currently holds focus.
pub fn window_focus_state(window: &tauri::WebviewWindow) -> WindowFocusState {
    #[cfg(target_os = "windows")]
    {
        if let Ok(hwnd) = window.hwnd() {
            return windows::hwnd_focus_state(hwnd.0 as isize);
        }
    }
    if window.is_focused().unwrap_or(false) {
        WindowFocusState::FocusedSelf
    } else {
        WindowFocusState::Unfocused
    }
}

/// Sets or clears screen-capture exclusion (`WDA_EXCLUDEFROMCAPTURE` / `WDA_NONE` on Windows)
/// on a Tauri window.
pub fn set_window_exclude_from_capture(window: &tauri::WebviewWindow, exclude: bool) {
    #[cfg(target_os = "windows")]
    {
        if let Ok(hwnd) = window.hwnd() {
            if let Err(err) = windows::set_hwnd_exclude_from_capture(hwnd.0 as isize, exclude) {
                tracing::warn!("Could not update window capture affinity: {err}");
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, exclude);
    }
}

/// Returns the physical monitor rectangle `(x, y, width, height)` containing `(px, py)`.
pub fn monitor_rect_from_point(px: i32, py: i32) -> Option<(i32, i32, u32, u32)> {
    #[cfg(target_os = "windows")]
    {
        windows::monitor_rect_from_point(px, py)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mon = Monitor::from_point(px, py).ok()?;
        let x = mon.x().ok()?;
        let y = mon.y().ok()?;
        let w = mon.width().ok()?;
        let h = mon.height().ok()?;
        Some((x, y, w, h))
    }
}

/// Direct main-thread helper that re-asserts topmost Z-order, visibility, capture affinity,
/// and focus on a Tauri overlay window. MUST be invoked on the Tauri UI main thread.
pub fn present_overlay_on_main_thread(
    window: &tauri::WebviewWindow,
    exclude_from_capture: bool,
) {
    let _ = window.unminimize();
    let _ = window.set_always_on_top(true);
    let _ = window.show();
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        windows::bring_hwnd_topmost(hwnd.0 as isize);
    }
    set_window_exclude_from_capture(window, exclude_from_capture);
    let _ = window.set_focus();
}

/// Re-asserts topmost Z-order and visibility on a Tauri overlay window so Alt+Tabbing
/// across borderless games never buries the overlay behind the game window.
/// Always dispatches onto the Tauri UI main thread to prevent cross-thread Win32/WebView2 deadlocks.
pub fn bring_overlay_to_front(window: &tauri::WebviewWindow) {
    let win = window.clone();
    let _ = window.run_on_main_thread(move || {
        let _ = win.unminimize();
        let _ = win.set_always_on_top(true);
        let _ = win.show();
        #[cfg(target_os = "windows")]
        if let Ok(hwnd) = win.hwnd() {
            windows::bring_hwnd_topmost(hwnd.0 as isize);
        }
        let _ = win.set_focus();
    });
}

/// Returns how many seconds have elapsed since the user's last mouse or keyboard input.
pub fn system_idle_seconds() -> Option<u64> {
    #[cfg(target_os = "windows")]
    {
        windows::system_idle_seconds()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Single-instance lock handle (kept alive for the full lifetime of the primary process).
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    inner: windows::SingleInstanceGuard,
    #[cfg(target_os = "linux")]
    socket_path: PathBuf,
    #[cfg(target_os = "linux")]
    listener: Option<std::os::unix::net::UnixListener>,
}

#[cfg(target_os = "linux")]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

/// Acquires the OS-level single-instance lock.
/// If another instance is already running, notifies it to show/focus its main window and returns `None`.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    {
        windows::acquire_single_instance().map(|inner| SingleInstanceGuard { inner })
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::net::{UnixListener, UnixStream};
        let socket_path = std::env::temp_dir().join("awakened-warframe-trade.sock");
        if UnixStream::connect(&socket_path).is_ok() {
            return None;
        }
        let _ = std::fs::remove_file(&socket_path);
        match UnixListener::bind(&socket_path) {
            Ok(listener) => Some(SingleInstanceGuard {
                socket_path,
                listener: Some(listener),
            }),
            Err(_) => None,
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Some(SingleInstanceGuard {})
    }
}

impl SingleInstanceGuard {
    /// Spawns a background listener that runs `on_wake` whenever a duplicate launch occurs.
    pub fn spawn_wake_listener(&mut self, on_wake: impl Fn() + Send + 'static) {
        #[cfg(target_os = "windows")]
        {
            self.inner.spawn_wake_listener(on_wake);
        }
        #[cfg(target_os = "linux")]
        {
            if let Some(listener) = self.listener.take() {
                let _ = std::thread::Builder::new()
                    .name("awt-single-instance-wake".into())
                    .spawn(move || {
                        for conn in listener.incoming() {
                            if conn.is_ok() {
                                on_wake();
                            }
                        }
                    });
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = on_wake;
        }
    }
}

/// Checks whether the app is registered to launch automatically on OS login.
pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_autostart_enabled()
    }
    #[cfg(target_os = "linux")]
    {
        dirs::config_dir()
            .map(|d| d.join("autostart").join("awakened-warframe-trade.desktop").exists())
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

/// Registers or removes the OS login autostart entry (`HKCU\...\Run` on Windows, XDG autostart on Linux).
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::set_autostart_enabled(enabled)
    }
    #[cfg(target_os = "linux")]
    {
        let dir = dirs::config_dir()
            .ok_or_else(|| "Could not resolve XDG config directory".to_string())?
            .join("autostart");
        let path = dir.join("awakened-warframe-trade.desktop");
        if enabled {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=Awakened Warframe Trade\nExec=\"{}\" --autostart\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            std::fs::write(&path, content).map_err(|e| e.to_string())
        } else {
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = enabled;
        Err("Autostart is not supported on this platform".into())
    }
}

/// True when a screenshot tool (ShareX, Snipping Tool, etc.) currently holds foreground focus.
pub fn is_screenshot_tool_foreground() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_screenshot_tool_foreground()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Runs the fast native OS OCR engine (`Windows.Media.Ocr` on Windows, `Tesseract` on Linux).
pub fn recognize_system(
    frame: &CapturedFrame,
    cfg: &crate::ocr::OcrConfig,
) -> Result<OcrResult, String> {
    #[cfg(target_os = "windows")]
    {
        let _ = cfg;
        windows::recognize_text(frame)
    }
    #[cfg(target_os = "linux")]
    {
        linux::recognize_text(frame, cfg)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (frame, cfg);
        Err("OCR is not implemented for this OS".into())
    }
}
