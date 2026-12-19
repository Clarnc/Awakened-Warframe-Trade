use crate::ocr::OcrConfig;
use crate::platform::CapturedFrame;

/// Smooth bilinear RGB upscale (RivenLens Pass 1: clean 1.5x RGB without destructive thresholding).
pub fn upscale_rgb(frame: &CapturedFrame, scale_x: f64, scale_y: f64) -> (CapturedFrame, f64, f64) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
        return (frame.clone(), 1.0, 1.0);
    }

    let sx_f = scale_x.clamp(1.0, 3.0);
    let sy_f = scale_y.clamp(1.0, 3.0);
    let out_w = ((w as f64) * sx_f).round().max(1.0) as usize;
    let out_h = ((h as f64) * sy_f).round().max(1.0) as usize;
    let actual_sx = (out_w as f64) / (w as f64);
    let actual_sy = (out_h as f64) / (h as f64);

    let inv_sx = (1.0 / actual_sx) as f32;
    let inv_sy = (1.0 / actual_sy) as f32;
    let mut out_rgba = vec![255u8; out_w * out_h * 4];

    // Precompute X bilinear lookup table once so the inner pixel loop avoids redundant floor/clamp work.
    let x_lut: Vec<(usize, usize, f32)> = (0..out_w)
        .map(|ox| {
            let sx = (ox as f32 + 0.5) * inv_sx - 0.5;
            let x0 = sx.floor().clamp(0.0, (w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            (x0 * 4, x1 * 4, fx)
        })
        .collect();

    for oy in 0..out_h {
        let sy = (oy as f32 + 0.5) * inv_sy - 0.5;
        let y0 = sy.floor().clamp(0.0, (h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(h - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);

        let row0 = y0 * w * 4;
        let row1 = y1 * w * 4;
        let out_row = oy * out_w * 4;

        for (ox, &(x0_off, x1_off, fx)) in x_lut.iter().enumerate() {
            let i00 = row0 + x0_off;
            let i10 = row0 + x1_off;
            let i01 = row1 + x0_off;
            let i11 = row1 + x1_off;
            let oidx = out_row + ox * 4;

            for c in 0..3 {
                let p00 = frame.rgba[i00 + c] as f32;
                let p10 = frame.rgba[i10 + c] as f32;
                let p01 = frame.rgba[i01 + c] as f32;
                let p11 = frame.rgba[i11 + c] as f32;
                let top = p00 + (p10 - p00) * fx;
                let bot = p01 + (p11 - p01) * fx;
                out_rgba[oidx + c] = (top + (bot - top) * fy).clamp(0.0, 255.0) as u8;
            }
            out_rgba[oidx + 3] = 255;
        }
    }

    let upscaled = CapturedFrame {
        screen_x: frame.screen_x,
        screen_y: frame.screen_y,
        width: out_w as u32,
        height: out_h as u32,
        cursor_x: frame.cursor_x * actual_sx,
        cursor_y: frame.cursor_y * actual_sy,
        rgba: out_rgba,
    };

    (upscaled, actual_sx, actual_sy)
}

/// RivenLens `isolate_card_text` recovery filter (`reader.py` lines 358-381):
/// Keeps Riven purple/lilac text (`min(R - G, B - G) * 8`) and neutral white/gray text while
/// suppressing colored element icons & background artwork, upscaled 2x.
pub fn isolate_riven_purple_text(frame: &CapturedFrame) -> (CapturedFrame, f64, f64) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
        return (frame.clone(), 1.0, 1.0);
    }

    let mut isolated = vec![255u8; w * h * 4];
    let mut max_purple = 0u8;

    for i in 0..(w * h) {
        let base = i * 4;
        let r = frame.rgba[base];
        let g = frame.rgba[base + 1];
        let b = frame.rgba[base + 2];

        // Suppress hot-pink/magenta custom cursors so they NEVER turn into white blobs over Riven text!
        let is_hot_pink_cursor = r > 160 && g < 80 && b > 60 && r.saturating_sub(g) > 95;
        if is_hot_pink_cursor {
            isolated[base] = 0;
            isolated[base + 1] = 0;
            isolated[base + 2] = 0;
            isolated[base + 3] = 255;
            continue;
        }

        let p_raw = r.saturating_sub(g).min(b.saturating_sub(g));
        max_purple = max_purple.max(p_raw);
        let purple = p_raw.saturating_sub(8).saturating_mul(8);

        let min_c = r.min(g).min(b);
        let max_c = r.max(g).max(b);
        let spread = max_c - min_c;
        let neutral_factor = 30u8.saturating_sub(spread).saturating_mul(8);
        let white_val = min_c.saturating_sub(40).saturating_mul(3);
        let neutral_white = ((white_val as u16 * neutral_factor as u16) / 255) as u8;

        let out = purple.max(neutral_white);
        isolated[base] = out;
        isolated[base + 1] = out;
        isolated[base + 2] = out;
        isolated[base + 3] = 255;
    }

    // If no purple Riven channel was present, fall back to clean 1.5x RGB upscale
    if max_purple <= 8 {
        return upscale_rgb(frame, 1.5, 1.5);
    }

    let iso_frame = CapturedFrame {
        screen_x: frame.screen_x,
        screen_y: frame.screen_y,
        width: frame.width,
        height: frame.height,
        cursor_x: frame.cursor_x,
        cursor_y: frame.cursor_y,
        rgba: isolated,
    };

    // 1.5x keeps thin lilac glyphs crisp while running ~44% faster on mid-range Windows 10 CPUs
    upscale_rgb(&iso_frame, 1.5, 1.5)
}

/// High-contrast black-on-white SDF & condensed-font preprocessor (used as fallback recovery pass).
pub fn preprocess_for_ocr(frame: &CapturedFrame, cfg: &OcrConfig) -> (CapturedFrame, f64, f64) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
        return (frame.clone(), 1.0, 1.0);
    }

    let lum_min = cfg.sdf_lum_min;
    let lum_max = cfg.sdf_lum_max.max(lum_min + 1.0);
    let lum_span = lum_max - lum_min;

    let mut filtered = vec![255u8; w * h * 4];
    for i in 0..(w * h) {
        let base = i * 4;
        let r = frame.rgba[base] as f32;
        let g = frame.rgba[base + 1] as f32;
        let b = frame.rgba[base + 2] as f32;

        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = max_c - min_c;
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;

        let is_riven_lilac = b >= 150.0 && r >= 125.0 && g >= 90.0 && b >= r - 15.0;
        let is_warm_gold_or_bronze_text = r >= 145.0 && g >= 100.0 && lum >= 115.0 && r >= b + 15.0;
        let is_hot_pink_cursor = r > 165.0 && g < 80.0 && b > 65.0 && (r - g) > 100.0;
        let is_vivid_non_text =
            is_hot_pink_cursor || (!is_riven_lilac && !is_warm_gold_or_bronze_text && sat > 125.0 && min_c < 85.0);

        let eff_lum = if is_riven_lilac {
            (lum * 1.18).min(255.0)
        } else if is_warm_gold_or_bronze_text {
            (lum * 1.12).min(255.0)
        } else {
            lum
        };

        let ink = if is_vivid_non_text || eff_lum < lum_min {
            255u8
        } else if eff_lum >= lum_max {
            0u8
        } else {
            let t = (eff_lum - lum_min) / lum_span;
            ((1.0 - t) * 255.0).clamp(0.0, 255.0) as u8
        };

        filtered[base] = ink;
        filtered[base + 1] = ink;
        filtered[base + 2] = ink;
        filtered[base + 3] = 255;
    }

    let tmp = CapturedFrame {
        screen_x: frame.screen_x,
        screen_y: frame.screen_y,
        width: frame.width,
        height: frame.height,
        cursor_x: frame.cursor_x,
        cursor_y: frame.cursor_y,
        rgba: filtered,
    };

    upscale_rgb(&tmp, cfg.scale_x, cfg.scale_y)
}
