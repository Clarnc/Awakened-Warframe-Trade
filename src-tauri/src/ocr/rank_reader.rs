//! Automatic Mod & Riven Rank-Pip Reader (ported from RivenLens `rank_reader.py` + `rapid_rank.py`).
//!
//! Reads the exact rank (0..=8 for Rivens, 0..=max_rank for standard/Primed/Galvanized mods)
//! directly from the physical cyan-lit vs. unlit diamond pips anchored below the card footer.
//! Includes `measure_footer_ink` to strip neural-OCR (PaddleOCR) vertical box inflation back to
//! the true glyph ink height before locating the pip strip.

use std::collections::VecDeque;

use crate::ocr::mod_parser::PixelRect;
use crate::platform::CapturedFrame;

fn box_blur_3x3(src: &[u8], w: usize, h: usize) -> Vec<i16> {
    let mut dst = vec![0i16; w * h];
    if w < 3 || h < 3 {
        for i in 0..(w * h) {
            dst[i] = src[i] as i16;
        }
        return dst;
    }
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            let mut sum = 0i32;
            let mut cnt = 0i32;
            for yy in y0..=y1 {
                let row = yy * w;
                for xx in x0..=x1 {
                    sum += src[row + xx] as i32;
                    cnt += 1;
                }
            }
            dst[y * w + x] = (sum / cnt) as i16;
        }
    }
    dst
}

fn otsu_threshold(gray: &[u8]) -> u8 {
    let mut hist = [0u32; 256];
    for &v in gray {
        hist[v as usize] += 1;
    }
    let total = gray.len() as f64;
    if total <= 0.0 {
        return 128;
    }
    let mut sum_all = 0.0;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += (i as f64) * (c as f64);
    }
    let mut sum_bg = 0.0;
    let mut w_bg = 0.0;
    let mut best_var = -1.0;
    let mut best_t = 128u8;
    for (t, &c) in hist.iter().enumerate() {
        w_bg += c as f64;
        if w_bg <= 0.0 {
            continue;
        }
        let w_fg = total - w_bg;
        if w_fg <= 0.0 {
            break;
        }
        sum_bg += (t as f64) * (c as f64);
        let m_bg = sum_bg / w_bg;
        let m_fg = (sum_all - sum_bg) / w_fg;
        let diff = m_bg - m_fg;
        let between = w_bg * w_fg * diff * diff;
        if between > best_var {
            best_var = between;
            best_t = t as u8;
        }
    }
    best_t
}

fn median_f64(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = vals.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        vals[n / 2]
    } else {
        (vals[n / 2 - 1] + vals[n / 2]) * 0.5
    }
}

/// Measures the true glyph ink height and baseline inside an OCR footer box (ported from
/// RivenLens `rapid_rank.py::measured_footer`). Essential for PaddleOCR whose DBNet `un_clip`
/// inflates `MR 13` text boxes to ~2x the physical glyph height.
fn measure_footer_ink(
    frame: &CapturedFrame,
    footer: PixelRect,
    grayscale: bool,
) -> Option<PixelRect> {
    let fw = frame.width as usize;
    let fh = frame.height as usize;
    if fw == 0
        || fh == 0
        || frame.rgba.len() < fw * fh * 4
        || !footer.x.is_finite()
        || !footer.y.is_finite()
        || !footer.w.is_finite()
        || !footer.h.is_finite()
        || footer.w <= 0.0
        || footer.h < 8.0
    {
        return None;
    }

    let pad = if grayscale { 0.0 } else { 0.2 * footer.h };
    let left = (footer.x - pad).floor().max(0.0) as usize;
    let top = footer.y.floor().max(0.0) as usize;
    let right = (footer.x + footer.w + pad).ceil().min(fw as f64) as usize;
    let bottom = (footer.y + footer.h).ceil().min(fh as f64) as usize;
    if right <= left + 2 || bottom <= top + 2 {
        return None;
    }

    let cw = right - left;
    let ch = bottom - top;
    let mut mask = vec![false; cw * ch];

    if grayscale {
        let mut gray = vec![0u8; cw * ch];
        for y in 0..ch {
            let src_row = (top + y) * fw;
            let dst_row = y * cw;
            for x in 0..cw {
                let idx = (src_row + left + x) * 4;
                let r = frame.rgba[idx] as u32;
                let g = frame.rgba[idx + 1] as u32;
                let b = frame.rgba[idx + 2] as u32;
                gray[dst_row + x] = ((299 * r + 587 * g + 114 * b) / 1000) as u8;
            }
        }
        let thresh = otsu_threshold(&gray);
        for i in 0..gray.len() {
            mask[i] = gray[i] > thresh;
        }
    } else {
        // Warframe Riven lavender/purple footer text (`b - g > 12 && b > 90 && r > 60`)
        for y in 0..ch {
            let src_row = (top + y) * fw;
            let dst_row = y * cw;
            for x in 0..cw {
                let idx = (src_row + left + x) * 4;
                let r = frame.rgba[idx] as i16;
                let g = frame.rgba[idx + 1] as i16;
                let b = frame.rgba[idx + 2] as i16;
                mask[dst_row + x] = (b - g > 12) && b > 90 && r > 60;
            }
        }
    }

    // 8-connected components extraction
    let mut visited = vec![false; cw * ch];
    let mut queue = VecDeque::new();
    let mut glyphs: Vec<(usize, usize, usize, usize)> = Vec::new();

    for sy in 0..ch {
        for sx in 0..cw {
            let start = sy * cw + sx;
            if !mask[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.push_back((sx, sy));
            let mut min_x = sx;
            let mut max_x = sx;
            let mut min_y = sy;
            let mut max_y = sy;
            let mut area = 0usize;

            while let Some((cx, cy)) = queue.pop_front() {
                area += 1;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);

                let y0 = cy.saturating_sub(1);
                let y1 = (cy + 1).min(ch - 1);
                let x0 = cx.saturating_sub(1);
                let x1 = (cx + 1).min(cw - 1);
                for ny in y0..=y1 {
                    let row = ny * cw;
                    for nx in x0..=x1 {
                        let ni = row + nx;
                        if mask[ni] && !visited[ni] {
                            visited[ni] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }

            let gw = max_x - min_x + 1;
            let gh = max_y - min_y + 1;
            let fill = (area as f64) / ((gw * gh) as f64);
            let gh_f = gh as f64;
            let gw_f = gw as f64;
            let touches_border = min_x == 0 || min_y == 0 || max_x + 1 >= cw || max_y + 1 >= ch;

            if !touches_border
                && gh >= 7
                && gh_f >= 0.30 * footer.h
                && gh_f <= 0.96 * footer.h
                && gw_f >= 0.10 * gh_f
                && gw_f <= (1.15 * gh_f).ceil()
                && (0.15..=0.85).contains(&fill)
            {
                glyphs.push((min_x, min_y, gw, gh));
            }
        }
    }

    let min_glyphs = if grayscale { 2 } else { 1 };
    if glyphs.len() < min_glyphs || glyphs.len() > 10 {
        return None;
    }

    let mut heights: Vec<f64> = glyphs.iter().map(|g| g.3 as f64).collect();
    let mut baselines: Vec<f64> = glyphs.iter().map(|g| (g.1 + g.3) as f64).collect();
    let ink_h = median_f64(&mut heights);
    let baseline = median_f64(&mut baselines);

    if ink_h < 7.0 {
        return None;
    }

    // Keep components consistent with the measured glyph row (drop stray border specks)
    let coherent: Vec<_> = glyphs
        .into_iter()
        .filter(|g| {
            ((g.3 as f64) - ink_h).abs() <= 0.25 * ink_h
                && (((g.1 + g.3) as f64) - baseline).abs() <= 0.25 * ink_h
        })
        .collect();
    if coherent.len() < min_glyphs {
        return None;
    }

    Some(PixelRect {
        x: footer.x,
        y: (top as f64) + baseline - ink_h,
        w: footer.w,
        h: ink_h,
    })
}

fn detect_rank_from_pips_raw(
    frame: &CapturedFrame,
    card_center_x: f64,
    footer: PixelRect,
    max_rank: usize,
    is_riven: bool,
) -> Option<u32> {
    if !(3..=10).contains(&max_rank) || footer.h < 5.0 {
        return None;
    }
    let fw = frame.width as usize;
    let fh = frame.height as usize;
    if fw == 0 || fh == 0 || frame.rgba.len() < fw * fh * 4 {
        return None;
    }

    let h = footer.h;
    let (y_start_mult, y_end_mult) = if is_riven { (2.1, 5.1) } else { (0.85, 3.8) };

    let x0 = (card_center_x - 10.5 * h)
        .round()
        .clamp(0.0, (fw - 1) as f64) as usize;
    let x1 = (card_center_x + 10.5 * h).round().clamp(0.0, fw as f64) as usize;
    let y0 = (footer.y + y_start_mult * h)
        .round()
        .clamp(0.0, (fh - 1) as f64) as usize;
    let y1 = (footer.y + y_end_mult * h)
        .round()
        .clamp(0.0, fh as f64) as usize;

    if x1 <= x0 + 8 || y1 <= y0 + 4 {
        return None;
    }

    let crop_w = x1 - x0;
    let crop_h = y1 - y0;

    // Normalize strip scale so glyph ink height corresponds to ~28px (matches RivenLens spacing)
    let scale = (28.0 / h).clamp(0.6, 3.5);
    let out_w = ((crop_w as f64) * scale).round().max(1.0) as usize;
    let out_h = ((crop_h as f64) * scale).round().max(1.0) as usize;

    let mut lum_raw = vec![0u8; out_w * out_h];
    let mut cyan_raw = vec![0u8; out_w * out_h];

    let inv_s = 1.0 / scale;
    for oy in 0..out_h {
        let sy = ((oy as f64) * inv_s)
            .floor()
            .clamp(0.0, (crop_h - 1) as f64) as usize
            + y0;
        let src_row = sy * fw;
        let dst_row = oy * out_w;
        for ox in 0..out_w {
            let sx = ((ox as f64) * inv_s)
                .floor()
                .clamp(0.0, (crop_w - 1) as f64) as usize
                + x0;
            let idx = (src_row + sx) * 4;
            let r = frame.rgba[idx];
            let g = frame.rgba[idx + 1];
            let b = frame.rgba[idx + 2];

            lum_raw[dst_row + ox] = r.max(g).max(b);
            cyan_raw[dst_row + ox] = g.saturating_sub(r).min(b.saturating_sub(r));
        }
    }

    let lum = box_blur_3x3(&lum_raw, out_w, out_h);
    let cyan = box_blur_3x3(&cyan_raw, out_w, out_h);

    let expected_center = ((card_center_x - x0 as f64) * scale).round() as i32;
    let half_span = (max_rank as f64 - 1.0) / 2.0;

    let min_spacing: usize = if max_rank >= 10 { 16 } else { 22 };
    let max_spacing: usize = if max_rank >= 10 { 34 } else { 42 };

    let mut best: Option<(f64, Vec<f64>)> = None;

    // Track whether the pip strip contains a strong glowing cyan pip bar (blooming maxed Riven).
    // If strong cyan is clearly present in the strip, never let Stage 1 return a false `R0` from
    // an unlit border artifact above/below the pips!
    let mut strip_max_cyan_run = 0usize;
    for y in 2..out_h.saturating_sub(2) {
        let row = y * out_w;
        let mut run = 0usize;
        for x in 0..out_w {
            if cyan[row + x] >= 22 {
                run += 1;
                strip_max_cyan_run = strip_max_cyan_run.max(run);
            } else {
                run = 0;
            }
        }
    }

    for spacing in min_spacing..=max_spacing {
        let offset = ((spacing as f64) * 0.16).round().max(3.0) as usize;
        if out_h <= offset * 2 + 4 {
            continue;
        }
        let half_step = (spacing / 2) as i32;

        for cx in ((expected_center - 22)..=(expected_center + 22)).step_by(2) {
            let mut xs = Vec::with_capacity(max_rank);
            let mut in_bounds = true;
            for idx in 0..max_rank {
                let px = (cx as f64 + (idx as f64 - half_span) * (spacing as f64)).round() as i32;
                if px - half_step < 0 || px + half_step >= out_w as i32 {
                    in_bounds = false;
                    break;
                }
                xs.push(px as usize);
            }
            if !in_bounds {
                continue;
            }

            let y_min = offset + 2;
            let y_max = (out_h - offset - 2).min(96);
            for y in y_min..y_max {
                let row_up = (y - offset) * out_w;
                let row_dn = (y + offset) * out_w;

                let mut weakest = i16::MAX;
                let mut sum_contrast = 0i32;

                for &px in &xs {
                    let tip = (lum[row_up + px] + lum[row_dn + px]) / 2;
                    let gap_l = (lum[row_up + px - half_step as usize]
                        + lum[row_dn + px - half_step as usize])
                        / 2;
                    let gap_r = (lum[row_up + px + half_step as usize]
                        + lum[row_dn + px + half_step as usize])
                        / 2;
                    let gap = (gap_l + gap_r) / 2;
                    let contrast = tip - gap;
                    weakest = weakest.min(contrast);
                    sum_contrast += contrast as i32;
                }

                let merit = (sum_contrast as f64) / (max_rank as f64) + (weakest as f64);
                if weakest >= 12 && merit >= 24.0 {
                    if best.as_ref().map(|(m, _)| merit > *m).unwrap_or(true) {
                        let colors: Vec<f64> = xs
                            .iter()
                            .map(|&px| ((cyan[row_up + px] + cyan[row_dn + px]) as f64) / 2.0)
                            .collect();
                        best = Some((merit, colors));
                    }
                }
            }
        }
    }

    if let Some((_, colors)) = best {
        // Dead-band guard (3..9) avoids misreading faded/anti-aliased boundaries
        if !colors.iter().any(|&v| v > 3.0 && v < 9.0) {
            let lit: Vec<bool> = colors.iter().map(|&v| v >= 9.0).collect();
            let rank = lit.iter().filter(|&&b| b).count();
            let contiguous =
                lit.iter().take(rank).all(|&b| b) && lit.iter().skip(rank).all(|&b| !b);
            if contiguous && (rank > 0 || strip_max_cyan_run < 24) {
                return Some(rank as u32);
            }
        }
    }

    // Stage 2 (Mod Bench bloom recovery): on smaller Mod Bench cards (1080p/1440p), brightly
    // glowing cyan pips bloom across the ~12px horizontal gaps between adjacent pips, lowering
    // horizontal `tip - gap` contrast while keeping strong VERTICAL cyan contrast along the pip row.
    if strip_max_cyan_run >= 16 && out_h >= 16 {
        let v_off = 9usize.min(out_h / 3);
        let mut best_row: Option<(f64, usize)> = None;
        let scan_x0 = (expected_center - (max_rank as i32 * 22)).max(0) as usize;
        let scan_x1 = (expected_center + (max_rank as i32 * 22)).min(out_w as i32) as usize;
        for y in v_off..(out_h - v_off) {
            let row = y * out_w;
            let row_up = (y - v_off) * out_w;
            let row_dn = (y + v_off) * out_w;
            let mut score = 0.0;
            let mut hot = 0usize;
            for x in scan_x0..scan_x1 {
                let c = cyan[row + x];
                if c >= 22 && lum[row + x] >= 155 {
                    let bg = (cyan[row_up + x] + cyan[row_dn + x]) / 2;
                    let vc = (c - bg).max(0) as f64;
                    if vc >= 12.0 {
                        score += vc;
                        hot += 1;
                    }
                }
            }
            if hot >= 14 && best_row.map(|(s, _)| score > s).unwrap_or(true) {
                best_row = Some((score, y));
            }
        }

        if let Some((_, py)) = best_row {
            let row = py * out_w;
            let row_up = (py - v_off) * out_w;
            let row_dn = (py + v_off) * out_w;
            // Sample the symmetric `max_rank` slot grid centered on `expected_center` at canonical
            // normalized spacing (~28..32px at 28/ink_h scale) and pick the cleanest contiguous split.
            let mut best_stage2: Option<(f64, usize)> = None;
            for spacing in (min_spacing.max(24))..=(max_spacing.min(36)) {
                for cx in ((expected_center - 16)..=(expected_center + 16)).step_by(2) {
                    let mut lit_flags = Vec::with_capacity(max_rank);
                    let mut in_bounds = true;
                    let mut quality = 0.0;
                    for idx in 0..max_rank {
                        let px = (cx as f64 + (idx as f64 - half_span) * (spacing as f64)).round()
                            as i32;
                        if px < 2 || px + 2 >= out_w as i32 {
                            in_bounds = false;
                            break;
                        }
                        let p = px as usize;
                        let c = cyan[row + p] as f64;
                        let l = lum[row + p] as f64;
                        let bg_c = ((cyan[row_up + p] + cyan[row_dn + p]) as f64) * 0.5;
                        let bg_l = ((lum[row_up + p] + lum[row_dn + p]) as f64) * 0.5;
                        let is_lit = c >= 20.0 && l >= 150.0 && (c - bg_c) >= 10.0;
                        let is_unlit_pip = c <= 10.0 && l >= 110.0 && (l - bg_l) >= 12.0;
                        if is_lit {
                            lit_flags.push(true);
                            quality += (c - bg_c).min(60.0);
                        } else if is_unlit_pip {
                            lit_flags.push(false);
                            quality += (l - bg_l).min(40.0);
                        } else {
                            in_bounds = false;
                            break;
                        }
                    }
                    if !in_bounds {
                        continue;
                    }
                    let rank = lit_flags.iter().filter(|&&b| b).count();
                    let contiguous = rank > 0
                        && lit_flags.iter().take(rank).all(|&b| b)
                        && lit_flags.iter().skip(rank).all(|&b| !b);
                    if contiguous {
                        let center_pen = ((cx - expected_center).abs() as f64) * 2.0;
                        let spacing_pen = ((spacing as f64) - 29.0).abs() * 3.0;
                        let total = quality - center_pen - spacing_pen;
                        if best_stage2.map(|(s, _)| total > s).unwrap_or(true) {
                            best_stage2 = Some((total, rank));
                        }
                    }
                }
            }
            if let Some((_, rank)) = best_stage2 {
                return Some(rank as u32);
            }
        }
    }

    None
}

/// Detects the exact mod rank (`0..=max_rank`) from the captured card pixels below `footer`.
///
/// For Rivens, automatically measures the actual glyph ink height inside `footer` first (solving
/// PaddleOCR's vertically inflated bounding boxes), with a grayscale and raw fallback.
pub fn detect_rank_from_pips(
    frame: &CapturedFrame,
    card_center_x: f64,
    footer: PixelRect,
    max_rank: usize,
    is_riven: bool,
) -> Option<u32> {
    if is_riven {
        if let Some(measured) = measure_footer_ink(frame, footer, false) {
            if let Some(rank) =
                detect_rank_from_pips_raw(frame, card_center_x, measured, max_rank, true)
            {
                return Some(rank);
            }
        }
        if let Some(measured) = measure_footer_ink(frame, footer, true) {
            if let Some(rank) =
                detect_rank_from_pips_raw(frame, card_center_x, measured, max_rank, true)
            {
                return Some(rank);
            }
        }
        // Unmeasured fallback: accept any rank if footer height looks tight (WinRT), or only > 0
        // if footer looks inflated (prevents ornamental borders below from falsely reading R0)
        let raw_rank = detect_rank_from_pips_raw(frame, card_center_x, footer, max_rank, true)?;
        if raw_rank > 0 || footer.h <= 22.0 {
            return Some(raw_rank);
        }
        return None;
    }

    detect_rank_from_pips_raw(frame, card_center_x, footer, max_rank, false)
}

/// Fallback Riven rank detector anchored directly to the detected purple description box when
/// `MR XX` text was occluded or split across boxes.
pub fn detect_riven_rank_from_desc_box(
    frame: &CapturedFrame,
    desc_box: PixelRect,
) -> Option<u32> {
    if desc_box.w < 120.0 || desc_box.h < 90.0 {
        return None;
    }
    let center_x = desc_box.x + desc_box.w * 0.5;
    let est_ink_h = (desc_box.w * 0.052).clamp(9.0, 26.0);
    let est_footer = PixelRect {
        x: desc_box.x + 8.0,
        y: desc_box.y + desc_box.h - est_ink_h * 1.45,
        w: desc_box.w - 16.0,
        h: est_ink_h,
    };
    detect_rank_from_pips_raw(frame, center_x, est_footer, 8, true)
}
