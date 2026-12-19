use std::path::PathBuf;
use std::process::Command;

use super::{CapturedFrame, OcrLine, OcrResult};

/// On Linux, Warframe (AppID 230410) runs via Steam Proton and writes `EE.log`
/// inside the Steam compatdata Wine prefix.
pub fn default_ee_log_path() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let candidates = [
        home.join(".local/share/Steam/steamapps/compatdata/230410/pfx/drive_c/users/steamuser/AppData/Local/Warframe/EE.log"),
        home.join(".steam/steam/steamapps/compatdata/230410/pfx/drive_c/users/steamuser/AppData/Local/Warframe/EE.log"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata/230410/pfx/drive_c/users/steamuser/AppData/Local/Warframe/EE.log"),
    ];

    candidates
        .into_iter()
        .find(|p| p.exists())
        .or_else(|| {
            Some(home.join(".local/share/Steam/steamapps/compatdata/230410/pfx/drive_c/users/steamuser/AppData/Local/Warframe/EE.log"))
        })
}

pub fn cursor_position() -> Option<(i32, i32)> {
    // Best-effort cursor query on X11 via xdotool; falls back to monitor center on Wayland.
    let output = Command::new("xdotool")
        .args(["getmouselocation", "--shell"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut x = None;
    let mut y = None;
    for line in text.lines() {
        if let Some(val) = line.strip_prefix("X=") {
            x = val.trim().parse().ok();
        } else if let Some(val) = line.strip_prefix("Y=") {
            y = val.trim().parse().ok();
        }
    }
    match (x, y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

/// Linux OCR adapter (uses system `tesseract`, automatically loading `warframe.traineddata`
/// trained on the configured Warframe fonts when present in `custom_tessdata_dir`).
pub fn recognize_text(
    frame: &CapturedFrame,
    cfg: &crate::ocr::OcrConfig,
) -> Result<OcrResult, String> {
    // Write raw PPM (simple uncompressed RGB format accepted natively by Tesseract) to /tmp
    let tmp_path = std::env::temp_dir().join("awt_ocr_frame.ppm");
    let mut ppm = format!("P6\n{} {}\n255\n", frame.width, frame.height).into_bytes();
    ppm.reserve((frame.width * frame.height * 3) as usize);
    for chunk in frame.rgba.chunks_exact(4) {
        ppm.push(chunk[0]);
        ppm.push(chunk[1]);
        ppm.push(chunk[2]);
    }
    std::fs::write(&tmp_path, ppm).map_err(|e| format!("Failed writing temp OCR frame: {e}"))?;

    let mut cmd = Command::new("tesseract");
    cmd.arg(&tmp_path).arg("stdout").arg("--psm").arg("6");
    if cfg.has_custom_traineddata {
        if let Some(ref dir) = cfg.custom_tessdata_dir {
            cmd.arg("--tessdata-dir").arg(dir).arg("-l").arg("warframe+eng");
        }
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to invoke tesseract (install tesseract-ocr): {e}"))?;

    let _ = std::fs::remove_file(&tmp_path);

    if !output.status.success() {
        return Err(format!(
            "tesseract failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let raw_text = String::from_utf8_lossy(&output.stdout).to_string();
    let lines = raw_text
        .lines()
        .enumerate()
        .filter_map(|(idx, l)| {
            let text = l.trim().to_string();
            if text.is_empty() {
                None
            } else {
                let cy = (idx as f64) * 24.0;
                Some(OcrLine {
                    text,
                    distance_px: (idx as f64) * 18.0,
                    min_x: 0.0,
                    max_x: frame.width as f64,
                    min_y: (cy - 10.0).max(0.0),
                    max_y: cy + 10.0,
                    center_x: (frame.width as f64) / 2.0,
                    center_y: cy,
                })
            }
        })
        .collect();

    Ok(OcrResult {
        raw_text,
        lines,
        cursor_x: frame.cursor_x,
        cursor_y: frame.cursor_y,
    })
}
