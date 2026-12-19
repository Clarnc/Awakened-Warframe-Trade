//! Pixel-level Hovered Warframe Mod Card Detector.
//!
//! Every expanded/hovered mod card in Warframe (Regular, Prime, Galvanized, Amalgam, Riven)
//! shares an unmistakable geometric signature that NO unhovered background card has:
//!   1. A solid near-black description rectangle (~175-340px wide × ~105-260px tall) containing
//!      bright title + stat text and a bottom chamfered pill (`PISTOL`/`RIFLE`/`MELEE` or `MR XX  ↻ N`).
//!   2. Bright ornate left/right/bottom card borders wrapping that dark box (purple for Rivens).
//!   3. Brighter artwork directly above the dark description box, with a dark capacity/polarity
//!      badge (`15 ∨`, `18 —`) in the top-right corner of the card.
//!
//! Detecting this exact dark description box in <2ms via 2D Summed-Area Tables (integral images)
//! lets us crop strictly to the hovered mod's text BEFORE running OCR — eliminating neighboring
//! cards completely and speeding up OCR by 3-4x.

use crate::ocr::PixelRect;
use crate::platform::CapturedFrame;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedModBox {
    /// Exact pixel rectangle of the hovered card's black description box (inside the 1x capture frame).
    pub desc_box: PixelRect,
    /// Estimated top-right capacity/polarity badge box (`15 ∨`, `18 —`).
    pub capacity_box: PixelRect,
    /// True if the ornate card frame around `desc_box` has strong Riven violet/purple chroma.
    pub is_riven_border: bool,
    pub confidence: f64,
}

struct IntegralGrid {
    w: usize, // width + 1
    data: Vec<u32>,
}

impl IntegralGrid {
    fn new(width: usize, height: usize, pred: impl Fn(usize, usize) -> bool) -> Self {
        let stride = width + 1;
        let mut data = vec![0u32; stride * (height + 1)];
        for y in 0..height {
            let mut row_sum = 0u32;
            let row_cur = (y + 1) * stride;
            let row_prev = y * stride;
            for x in 0..width {
                if pred(x, y) {
                    row_sum += 1;
                }
                data[row_cur + x + 1] = data[row_prev + x + 1] + row_sum;
            }
        }
        Self { w: stride, data }
    }

    #[inline]
    fn sum(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> u32 {
        if x1 <= x0 || y1 <= y0 {
            return 0;
        }
        let a = self.data[y0 * self.w + x0];
        let b = self.data[y0 * self.w + x1];
        let c = self.data[y1 * self.w + x0];
        let d = self.data[y1 * self.w + x1];
        d + a - b - c
    }

    #[inline]
    fn frac(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> f64 {
        if x1 <= x0 || y1 <= y0 {
            return 0.0;
        }
        let area = ((x1 - x0) * (y1 - y0)) as f64;
        self.sum(x0, y0, x1, y1) as f64 / area
    }
}

#[inline]
fn is_dark_panel_bg(r: u8, g: u8, b: u8) -> bool {
    let lum = (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    // Covers ALL Warframe mod description panel backgrounds:
    // - Near-black / slate (Riven, Prime, Galvanized, Amalgam, Silver Uncommon)
    // - Dark olive-brown (Gold Rare mods like Animal Instinct)
    // - Dark copper-brown (Bronze Common mods like Necramech Fury)
    lum <= 72 && max_c <= 94 && (max_c - min_c) <= 52
}

#[inline]
fn is_bright_frame_or_text(r: u8, g: u8, b: u8) -> bool {
    let lum = (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000;
    // Exclude vivid hot-pink/magenta custom cursors from counting as "text"
    let is_hot_pink_cursor = r > 165 && g < 75 && b > 65 && r.saturating_sub(g) > 105;
    lum >= 92 && !is_hot_pink_cursor
}

#[inline]
fn is_riven_purple_pixel(r: u8, g: u8, b: u8) -> bool {
    // Riven ornate frame / lilac glow: both R and B strongly exceed G
    b >= 115 && r >= 90 && b.saturating_sub(g) >= 28 && r.saturating_sub(g) >= 18
}

/// Crops `frame` cleanly to `rect`, keeping cursor coordinates & screen offset exact!
pub fn crop_frame_to_rect(frame: &CapturedFrame, rect: PixelRect, pad: i32) -> CapturedFrame {
    let fw = frame.width as i32;
    let fh = frame.height as i32;
    let x0 = (rect.x.floor() as i32 - pad).clamp(0, fw.saturating_sub(1)) as u32;
    let y0 = (rect.y.floor() as i32 - pad).clamp(0, fh.saturating_sub(1)) as u32;
    let x1 = ((rect.x + rect.w).ceil() as i32 + pad).clamp((x0 + 1) as i32, fw) as u32;
    let y1 = ((rect.y + rect.h).ceil() as i32 + pad).clamp((y0 + 1) as i32, fh) as u32;

    let cw = x1 - x0;
    let ch = y1 - y0;
    let full_stride = (frame.width * 4) as usize;
    let row_bytes = (cw * 4) as usize;
    let x_off = (x0 * 4) as usize;

    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for row in y0..y1 {
        let start = (row as usize) * full_stride + x_off;
        let end = start + row_bytes;
        if end <= frame.rgba.len() {
            rgba.extend_from_slice(&frame.rgba[start..end]);
        }
    }

    CapturedFrame {
        screen_x: frame.screen_x + x0 as i32,
        screen_y: frame.screen_y + y0 as i32,
        width: cw,
        height: ch,
        cursor_x: frame.cursor_x - x0 as f64,
        cursor_y: frame.cursor_y - y0 as f64,
        rgba,
    }
}

/// Detects the exact hovered Warframe mod card's dark description rectangle inside `frame`.
///
/// Works regardless of where the cursor rests along the hovered mod card (top artwork,
/// top-right capacity badge, middle of stats, or bottom border). Returns `None` if no
/// expanded mod card description box is present (e.g. Relic rewards or non-mod screens).
pub fn detect_hovered_mod_box(frame: &CapturedFrame) -> Option<DetectedModBox> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w < 220 || h < 200 || frame.rgba.len() < w * h * 4 {
        return None;
    }

    let dark_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_dark_panel_bg(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let bright_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_bright_frame_or_text(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let purple_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_riven_purple_pixel(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });

    // Step 1: Coarse search over plausible mod description box widths & heights
    // (covers 1-stat common/uncommon cards ~88-112px tall up to dense 4-stat spliced Rivens ~268px tall,
    // across 720p, 1080p, 1440p, and 4K / high-DPI Windows UI scales).
    let step = 8usize;
    let widths = [180usize, 204, 228, 252, 276, 304, 336];
    let heights = [88usize, 108, 132, 160, 188, 216, 244, 268];

    let cx = frame.cursor_x;
    let cy = frame.cursor_y;

    // Detect if the cursor itself is ALREADY resting inside a dark description panel with bright text
    // (when true, a collapsed card 150px below the cursor must never steal the lock!).
    let cur_x0 = (cx as usize).saturating_sub(28);
    let cur_x1 = ((cx as usize) + 28).min(w);
    let cur_y0 = (cy as usize).saturating_sub(24);
    let cur_y1 = ((cy as usize) + 24).min(h);
    let cursor_in_dark_text_panel = dark_sat.frac(cur_x0, cur_y0, cur_x1, cur_y1) >= 0.32
        && bright_sat.frac(cur_x0, cur_y0, cur_x1, cur_y1) >= 0.05;

    let mut best: Option<(f64, usize, usize, usize, usize)> = None;

    for &bw in &widths {
        if bw + 24 >= w {
            continue;
        }
        // Only scan x positions where the cursor falls inside the card's horizontal bounds
        let x_min = ((cx - bw as f64 - 28.0).max(2.0)) as usize;
        let x_max = ((cx + 28.0).min((w - bw - 2) as f64)) as usize;
        if x_min >= x_max {
            continue;
        }

        for &bh in &heights {
            if bh + 40 >= h {
                continue;
            }
            // Description box sits in the lower half of the hovered card:
            // - If cursor is already inside a dark text panel: box top `y0` cannot be far below `cy`!
            // - If cursor is up on the artwork / capacity badge: `y0` is at most ~0.92 * bw below `cy`.
            let y_min = ((cy - bh as f64 - 45.0).max(24.0)) as usize;
            let max_below = if cursor_in_dark_text_panel {
                36.0
            } else {
                bw as f64 * 0.92
            };
            let y_max = ((cy + max_below).min((h - bh - 8) as f64)) as usize;
            if y_min >= y_max {
                continue;
            }

            let mut x0 = x_min;
            while x0 <= x_max {
                let x1 = x0 + bw;
                let mut y0 = y_min;
                while y0 <= y_max {
                    let y1 = y0 + bh;

                    // 1. Interior must be dark panel background with visible text in BOTH upper
                    //    half (title) and lower half (stats + pill). Dense 4-stat Rivens pack 7-9
                    //    bright lines so `dark_in` can dip to ~0.34 and `bright_in` reach ~0.52!
                    let dark_in = dark_sat.frac(x0, y0, x1, y1);
                    if dark_in < 0.34 {
                        y0 += step;
                        continue;
                    }
                    let bright_in = bright_sat.frac(x0, y0, x1, y1);
                    if !(0.035..=0.52).contains(&bright_in) {
                        y0 += step;
                        continue;
                    }
                    // Dark panel + bright text together must account for the vast majority of the interior
                    if dark_in + bright_in < 0.62 {
                        y0 += step;
                        continue;
                    }
                    let mid_y = (y0 + y1) / 2;
                    let dark_upper = dark_sat.frac(x0 + 6, y0 + 2, x1 - 6, mid_y);
                    let dark_lower = dark_sat.frac(x0 + 6, mid_y, x1 - 6, y1 - 2);
                    let dark_top_strip = dark_sat.frac(x0 + 8, y0 + 2, x1 - 8, (y0 + 20).min(y1));
                    if dark_upper < 0.26 || dark_lower < 0.26 || dark_top_strip < 0.24 {
                        y0 += step;
                        continue;
                    }
                    let bright_upper = bright_sat.frac(x0 + 8, y0 + 2, x1 - 8, mid_y);
                    let bright_lower = bright_sat.frac(x0 + 8, mid_y, x1 - 8, y1 - 2);
                    if bright_upper < 0.025 || bright_upper > 0.58 || bright_lower < 0.025 {
                        y0 += step;
                        continue;
                    }

                    // 1b. Reject false multi-card grid locks (bright vertical card border or empty
                    //     gap running top-to-bottom anywhere through the middle half of a wide box).
                    //     Prevents Arsenal boxes from spanning two adjacent cards (e.g. Lethal Torrent
                    //     + Amalgam Barrel Diffusion).
                    if bw >= 220 {
                        let scan_x0 = x0 + bw / 4;
                        let scan_x1 = x1.saturating_sub(bw / 4);
                        let mut has_vertical_seam = false;
                        let mut sx = scan_x0;
                        while sx + 8 <= scan_x1 {
                            let strip_bright = bright_sat.frac(
                                sx,
                                y0 + 6,
                                sx + 8,
                                y1.saturating_sub(6),
                            );
                            let strip_dark = dark_sat.frac(
                                sx,
                                y0 + 6,
                                sx + 8,
                                y1.saturating_sub(6),
                            );
                            if strip_bright > 0.44 || (strip_bright > 0.28 && strip_dark < 0.16) {
                                has_vertical_seam = true;
                                break;
                            }
                            sx += 6;
                        }
                        if has_vertical_seam {
                            y0 += step;
                            continue;
                        }
                    }

                    // 1c. Reject collapsed unhovered Riven cards (always ~82-95px tall with purple border)!
                    //     A real hovered expanded Riven card is NEVER <122px tall.
                    let p_l = purple_sat.frac(x0.saturating_sub(14), y0, x0, y1);
                    let p_r = purple_sat.frac(x1, y0, (x1 + 14).min(w), y1);
                    let p_b = purple_sat.frac(x0, y1, x1, (y1 + 14).min(h));
                    let looks_purple_riven = (p_l + p_r + p_b) / 3.0 >= 0.14;
                    if looks_purple_riven && bh < 120 {
                        y0 += step;
                        continue;
                    }

                    // 2. Artwork directly above `y0` is ALWAYS brighter / less solid-dark than the
                    //    description panel — true for EVERY mod rarity (Gold, Silver, Bronze, Prime, Riven)!
                    let art_y0 = y0.saturating_sub(48);
                    let art_y1 = y0.saturating_sub(4);
                    let art_dark = dark_sat.frac(x0 + 12, art_y0, x1 - 12, art_y1);
                    let top_transition = (dark_in - art_dark).max(0.0);
                    if top_transition < 0.10 && art_dark > 0.42 {
                        y0 += step;
                        continue;
                    }

                    // 3. Edge alignment & border checks:
                    //    - Penalize slicing through the middle of a dark panel (`left_out_dark` / `right_out_dark`
                    //      high — prevents Angstrum shifting right and cutting off "Ang" -> "Strun"!)
                    //    - Reward ornate left/right/bottom borders as soft bonuses.
                    let lx0 = x0.saturating_sub(14);
                    let lx1 = x0.saturating_sub(1);
                    let rx0 = (x1 + 1).min(w);
                    let rx1 = (x1 + 14).min(w);
                    let left_border_b = bright_sat.frac(lx0, y0 + 6, lx1, y1.saturating_sub(6));
                    let right_border_b = bright_sat.frac(rx0, y0 + 6, rx1, y1.saturating_sub(6));
                    let left_out_dark = dark_sat.frac(lx0, y0 + 6, lx1, y1.saturating_sub(6));
                    let right_out_dark = dark_sat.frac(rx0, y0 + 6, rx1, y1.saturating_sub(6));
                    // Reject horizontally shifted slices that cut straight through the card's own dark interior!
                    if left_out_dark > 0.56 || right_out_dark > 0.56 {
                        y0 += step;
                        continue;
                    }
                    let side_contrast = ((dark_in - left_out_dark).max(0.0)
                        + (dark_in - right_out_dark).max(0.0))
                        * 0.5;
                    let side_border_score = (left_border_b + right_border_b) * 0.5;

                    let bot_y0 = (y1 + 2).min(h);
                    let bot_y1 = (y1 + 20).min(h);
                    let bot_bright = bright_sat.frac(x0 + 10, bot_y0, x1 - 10, bot_y1);
                    let bot_out_dark = dark_sat.frac(x0 + 10, bot_y0, x1 - 10, bot_y1);
                    let bot_break = (dark_in - bot_out_dark).max(0.0);
                    // Penalize slicing vertically through the middle of a dark stat panel (e.g.
                    // stopping right below a Riven's title while all 4 stat lines continue below y1!).
                    let bot_cut_penalty = if bot_out_dark > 0.46 && bot_bright < 0.34 {
                        (bot_out_dark - 0.40) * 1.15
                    } else {
                        0.0
                    };

                    // 4. Bonus: Top-right dark capacity+polarity badge (`18 ∨`, `15 —`)
                    let cap_bonus = {
                        let cap_w = (bw as f64 * 0.30) as usize;
                        let cap_h = (bw as f64 * 0.16) as usize;
                        let mut found = 0.0;
                        for &art_ratio in &[0.62f64, 0.78f64] {
                            let cap_y1 = y0.saturating_sub((bw as f64 * art_ratio) as usize);
                            let cap_y0 = cap_y1.saturating_sub(cap_h);
                            let cap_x0 = x1.saturating_sub(cap_w + 6);
                            let cap_x1 = x1.saturating_sub(1);
                            if cap_y0 > 2 && cap_y1 > cap_y0 + 6 && cap_x1 > cap_x0 + 12 {
                                let cap_dark = dark_sat.frac(cap_x0, cap_y0, cap_x1, cap_y1);
                                let cap_text = bright_sat.frac(cap_x0, cap_y0, cap_x1, cap_y1);
                                if cap_dark >= 0.25 && cap_text >= 0.08 {
                                    found = 0.20;
                                    break;
                                }
                            }
                        }
                        found
                    };

                    // 5. Strong priority for cursor containment inside the card's description box
                    //    (or directly on its artwork above) + bonus for full expanded card height!
                    let cursor_inside_desc = cx >= (x0 as f64 - 22.0)
                        && cx <= (x1 as f64 + 22.0)
                        && cy >= (y0 as f64 - 16.0)
                        && cy <= (y1 as f64 + 18.0);
                    let cursor_bonus = if cursor_inside_desc {
                        0.85
                    } else if cy < y0 as f64 {
                        // Cursor resting on artwork above this description box
                        let dist_above = ((y0 as f64 - cy) / (bw as f64)).min(1.2);
                        (0.35 - dist_above * 0.30).max(0.0)
                    } else {
                        0.0
                    };

                    // Prefer full expanded boxes over tiny 88px collapsed strips when both match
                    let height_bonus = ((bh as f64 - 88.0) / 140.0).clamp(0.0, 1.0) * 0.32;

                    // Keep dx penalty gentle so hovering near the left/right border doesn't shift the box!
                    let box_cx = (x0 + x1) as f64 / 2.0;
                    let dx_norm = ((cx - box_cx).abs() / (bw as f64)).min(1.0);
                    let score = (dark_in + bright_in * 0.65).min(1.0) * 1.10
                        + top_transition * 0.75
                        + side_border_score.min(0.65) * 0.45
                        + side_contrast.min(0.65) * 0.45
                        + bot_bright.min(0.65) * 0.30
                        + bot_break.min(0.65) * 0.25
                        + cap_bonus
                        + cursor_bonus
                        + height_bonus
                        - bot_cut_penalty
                        - dx_norm * 0.18;

                    if best.map(|(s, ..)| score > s).unwrap_or(true) {
                        best = Some((score, x0, y0, x1, y1));
                    }

                    y0 += step;
                }
                x0 += step;
            }
        }
    }

    let (best_score, mut x0, mut y0, mut x1, mut y1) = best?;
    if best_score < 1.15 {
        return None;
    }

    // Step 2: Refine all 4 box edges to 1px precision WITHOUT ever shrinking past a bright
    // centered title row (`Animal Instinct`, `Gunslinger`) or bottom category pill!
    let row_dark_frac = |y: usize, lx: usize, rx: usize| -> f64 {
        dark_sat.frac(lx, y, rx, (y + 1).min(h))
    };
    let row_bright_frac = |y: usize, lx: usize, rx: usize| -> f64 {
        bright_sat.frac(lx, y, rx, (y + 1).min(h))
    };
    let col_dark_frac = |x: usize, ty: usize, by: usize| -> f64 {
        dark_sat.frac(x, ty, (x + 1).min(w), by)
    };

    let inner_lx = (x0 + 12).min(x1.saturating_sub(1));
    let inner_rx = x1.saturating_sub(12).max(inner_lx + 1);
    let row_is_panel_or_text = |y: usize| -> bool {
        let d = row_dark_frac(y, inner_lx, inner_rx);
        if d >= 0.48 {
            return true;
        }
        // Centered title/stat row: dark left/right panel margins with bright text in the middle
        // (relaxed margin threshold so wide titles like `Necrophagic Vigor` are never clipped!)
        let b = row_bright_frac(y, inner_lx, inner_rx);
        let ml = row_dark_frac(y, (x0 + 3).min(w), (x0 + 18).min(w));
        let mr = row_dark_frac(y, x1.saturating_sub(18), x1.saturating_sub(3));
        d >= 0.22 && b >= 0.10 && (ml + mr) * 0.5 >= 0.34
    };

    // Snap top edge `y0` (expand up at most 22px into dark panel/title; never eat into artwork!)
    let orig_y0 = y0;
    let orig_x0 = x0;
    let orig_x1 = x1;
    for _ in 0..22 {
        if y0 > 2 && orig_y0.saturating_sub(y0) < 22 && row_is_panel_or_text(y0 - 1) {
            y0 -= 1;
        } else {
            break;
        }
    }
    for _ in 0..20 {
        if y0 + 78 < y1 && row_dark_frac(y0, inner_lx, inner_rx) < 0.25 && !row_is_panel_or_text(y0)
        {
            y0 += 1;
        } else {
            break;
        }
    }

    // Snap bottom edge `y1` (expand down through dark panel & footer pill; never chop off Riven stats or pill text)
    for _ in 0..44 {
        if y1 + 2 < h && row_is_panel_or_text(y1) {
            y1 += 1;
        } else {
            break;
        }
    }
    for _ in 0..20 {
        if y1 > y0 + 78
            && row_dark_frac(y1 - 1, inner_lx, inner_rx) < 0.25
            && !row_is_panel_or_text(y1 - 1)
        {
            y1 -= 1;
        } else {
            break;
        }
    }

    // Snap left & right edges `x0`, `x1` (bounded to ±16px max expansion so dark UI next to the card
    // can never stretch the crop into a huge 350px+ box!)
    let inner_ty = (y0 + 10).min(y1.saturating_sub(1));
    let inner_by = y1.saturating_sub(10).max(inner_ty + 1);
    for _ in 0..16 {
        if x0 > 2
            && orig_x0.saturating_sub(x0) < 16
            && col_dark_frac(x0 - 1, inner_ty, inner_by) >= 0.54
        {
            x0 -= 1;
        } else {
            break;
        }
    }
    for _ in 0..20 {
        if x0 + 140 < x1 && col_dark_frac(x0, inner_ty, inner_by) < 0.42 {
            x0 += 1;
        } else {
            break;
        }
    }
    for _ in 0..16 {
        if x1 + 2 < w
            && x1.saturating_sub(orig_x1) < 16
            && col_dark_frac(x1, inner_ty, inner_by) >= 0.54
        {
            x1 += 1;
        } else {
            break;
        }
    }
    for _ in 0..20 {
        if x1 > x0 + 140 && col_dark_frac(x1 - 1, inner_ty, inner_by) < 0.42 {
            x1 -= 1;
        } else {
            break;
        }
    }

    let final_w = x1.saturating_sub(x0);
    let final_h = y1.saturating_sub(y0);
    if final_w < 140 || final_w > 368 || final_h < 78 || final_h > 290 {
        return None;
    }

    // Check if the ornate border immediately outside `desc_box` is vivid Riven purple!
    let p_left = purple_sat.frac(x0.saturating_sub(18), y0, x0, y1);
    let p_right = purple_sat.frac(x1, y0, (x1 + 18).min(w), y1);
    let p_bot = purple_sat.frac(x0, y1, x1, (y1 + 18).min(h));
    let is_riven_border = (p_left + p_right + p_bot) / 3.0 >= 0.14;

    // A real hovered expanded Riven card is NEVER ~86px tall (that's an unhovered collapsed Riven)!
    if is_riven_border && final_h < 118 {
        return None;
    }

    let fw_f = final_w as f64;
    let cap_w = (fw_f * 0.28).round();
    let cap_h = (fw_f * 0.14).round();
    let cap_y = (y0 as f64 - fw_f * 0.78).max(0.0);
    let cap_x = (x1 as f64 - cap_w - 2.0).max(0.0);

    Some(DetectedModBox {
        desc_box: PixelRect {
            x: x0 as f64,
            y: y0 as f64,
            w: final_w as f64,
            h: final_h as f64,
        },
        capacity_box: PixelRect {
            x: cap_x,
            y: cap_y,
            w: cap_w,
            h: cap_h,
        },
        is_riven_border,
        confidence: best_score,
    })
}

#[inline]
fn is_tooltip_dark_bg(r: u8, g: u8, b: u8) -> bool {
    let lum = (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    lum <= 68 && max_c <= 88 && (max_c - min_c) <= 44
}

#[inline]
fn pixel_lum(rgba: &[u8], w: usize, x: usize, y: usize) -> u32 {
    let idx = (y * w + x) * 4;
    let r = rgba[idx];
    let g = rgba[idx + 1];
    let b = rgba[idx + 2];
    if r > 165 && g < 75 && b > 65 && r.saturating_sub(g) > 105 {
        return 0; // ignore hot-pink Warframe cursor
    }
    (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000
}

#[inline]
fn is_tooltip_white_text(r: u8, g: u8, b: u8) -> bool {
    let lum = (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000;
    let is_hot_pink_cursor = r > 165 && g < 75 && b > 65 && r.saturating_sub(g) > 105;
    lum >= 120 && !is_hot_pink_cursor
}

#[inline]
fn is_cyan_mod_pip(r: u8, g: u8, b: u8) -> bool {
    b >= 150 && g >= 115 && b.saturating_sub(r) >= 40
}

#[inline]
fn is_glowing_mod_frame(r: u8, g: u8, b: u8) -> bool {
    let lum = (299u32 * r as u32 + 587u32 * g as u32 + 114u32 * b as u32) / 1000;
    let is_hot_pink_cursor = r > 165 && g < 75 && b > 65 && r.saturating_sub(g) > 105;
    lum >= 165 && !is_hot_pink_cursor
}

/// Detects Warframe's Inventory / Prime Parts / Foundry popup tooltip rectangle adjacent to the
/// cursor (to the right, or to the left near the screen edge).
///
/// Every Inventory tooltip has a crisp 1px neutral grey rectangular border enclosing a solid dark panel
/// with bold ALL-CAPS white title text at the top. Cropping strictly to this tooltip eliminates
/// all 15-25 surrounding inventory grid tiles before PaddleOCR runs.
pub fn detect_inventory_tooltip_box(frame: &CapturedFrame) -> Option<PixelRect> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w < 220 || h < 160 || frame.rgba.len() < w * h * 4 {
        return None;
    }

    let dark_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_tooltip_dark_bg(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let white_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_tooltip_white_text(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let purple_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_riven_purple_pixel(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let cyan_pip_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_cyan_mod_pip(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });
    let glow_frame_sat = IntegralGrid::new(w, h, |x, y| {
        let idx = (y * w + x) * 4;
        is_glowing_mod_frame(frame.rgba[idx], frame.rgba[idx + 1], frame.rgba[idx + 2])
    });

    // If the region around the cursor is surrounded by vivid Riven purple borders or bright cyan
    // mod-rank pips (Mods / Rivens screen), never mis-detect mod cards as an Inventory tooltip!
    let cur_x0 = (frame.cursor_x as usize).saturating_sub(90);
    let cur_x1 = ((frame.cursor_x as usize) + 90).min(w);
    let cur_y0 = (frame.cursor_y as usize).saturating_sub(90);
    let cur_y1 = ((frame.cursor_y as usize) + 90).min(h);
    if purple_sat.frac(cur_x0, cur_y0, cur_x1, cur_y1) >= 0.08 {
        return None;
    }

    // A vertical border pixel is a subtle-to-bright stroke (lum >= 22) that stands out from
    // an adjacent darker pixel horizontally (x±2), filtering out flat grey glow interiors.
    let is_v_border = |x: usize, y: usize| -> bool {
        let l = pixel_lum(&frame.rgba, w, x, y);
        if l < 22 {
            return false;
        }
        let l_left = if x >= 2 {
            pixel_lum(&frame.rgba, w, x - 2, y)
        } else {
            0
        };
        let l_right = if x + 2 < w {
            pixel_lum(&frame.rgba, w, x + 2, y)
        } else {
            0
        };
        l.saturating_sub(l_left) >= 6 || l.saturating_sub(l_right) >= 6
    };

    // A horizontal border pixel is lum >= 22 standing out from y±2 vertically.
    let is_h_border = |x: usize, y: usize| -> bool {
        let l = pixel_lum(&frame.rgba, w, x, y);
        if l < 22 {
            return false;
        }
        let l_up = if y >= 2 {
            pixel_lum(&frame.rgba, w, x, y - 2)
        } else {
            0
        };
        let l_dn = if y + 2 < h {
            pixel_lum(&frame.rgba, w, x, y + 2)
        } else {
            0
        };
        l.saturating_sub(l_up) >= 6 || l.saturating_sub(l_dn) >= 6
    };

    // Helper: fraction of rows in [y0..y1] that have a vertical border pixel within x±1
    let v_border_frac = |x: usize, y0: usize, y1: usize| -> f64 {
        if y1 <= y0 {
            return 0.0;
        }
        let lx = x.saturating_sub(1);
        let rx = (x + 1).min(w - 1);
        let mut hits = 0usize;
        for y in y0..y1 {
            if (lx..=rx).any(|xx| is_v_border(xx, y)) {
                hits += 1;
            }
        }
        hits as f64 / (y1 - y0) as f64
    };

    // Helper: fraction of columns in [x0..x1] that have a horizontal border pixel within y±1
    let h_border_frac = |y: usize, x0: usize, x1: usize| -> f64 {
        if x1 <= x0 {
            return 0.0;
        }
        let ty = y.saturating_sub(1);
        let by = (y + 1).min(h - 1);
        let mut hits = 0usize;
        for x in x0..x1 {
            if (ty..=by).any(|yy| is_h_border(x, yy)) {
                hits += 1;
            }
        }
        hits as f64 / (x1 - x0) as f64
    };

    // Step 1: Collect candidate vertical border segments near cursor Y (run >= 54px)
    // Storing segments overlapping the cursor's vertical band prevents a taller grid-tile edge
    // in another row of the same column from shadowing the actual tooltip border!
    let cx = frame.cursor_x;
    let cy = frame.cursor_y;
    let mut v_edges: Vec<(usize, usize, usize)> = Vec::new(); // (x, run_y0, run_y1)
    let min_v_run = 54usize;
    let mut x = 2usize;
    while x + 2 < w {
        let mut y = 1usize;
        let mut best_near_cy: Option<(usize, usize)> = None;
        while y + 1 < h {
            if is_v_border(x, y) {
                let start = y;
                let mut gaps = 0usize;
                let mut end = y;
                y += 1;
                while y + 1 < h {
                    let hit = (x.saturating_sub(1)..=(x + 1).min(w - 1))
                        .any(|xx| is_v_border(xx, y));
                    if hit {
                        end = y;
                        gaps = 0;
                    } else {
                        gaps += 1;
                        if gaps > 4 {
                            break;
                        }
                    }
                    y += 1;
                }
                if end.saturating_sub(start) >= min_v_run
                    && cy >= (start as f64) - 65.0
                    && cy <= (end as f64) + 65.0
                {
                    if best_near_cy
                        .map(|(s, e)| (end - start) > (e - s))
                        .unwrap_or(true)
                    {
                        best_near_cy = Some((start, end));
                    }
                }
            } else {
                y += 1;
            }
        }
        if let Some((ry0, ry1)) = best_near_cy {
            // Merge adjacent 1-3px duplicate columns only when they overlap vertically
            if let Some(last) = v_edges.last_mut() {
                if x.saturating_sub(last.0) <= 3 && ry0 <= last.2 && ry1 >= last.1 {
                    if (ry1 - ry0) > (last.2 - last.1) {
                        *last = (x, ry0, ry1);
                    }
                    x += 1;
                    continue;
                }
            }
            v_edges.push((x, ry0, ry1));
        }
        x += 1;
    }

    if v_edges.len() < 2 {
        return None;
    }

    let mut best: Option<(f64, PixelRect)> = None;

    for i in 0..v_edges.len() {
        let (x0, ly0, ly1) = v_edges[i];
        for &(x1, ry0, ry1) in v_edges.iter().skip(i + 1) {
            let bw = x1.saturating_sub(x0);
            if !(110..=440).contains(&bw) {
                continue;
            }

            // Tooltip ALWAYS sits strictly outside the cursor (right of cursor, or left of cursor
            // near the right edge) — requiring gap >= +4px prevents ever locking onto a hovered mod card!
            let right_side_gap = (x0 as f64) - cx;
            let left_side_gap = cx - (x1 as f64);
            let is_right_adjacent = (4.0..=185.0).contains(&right_side_gap);
            let is_left_adjacent = (4.0..=185.0).contains(&left_side_gap);
            if !is_right_adjacent && !is_left_adjacent {
                continue;
            }

            let y0 = ly0.max(ry0);
            let y1 = ly1.min(ry1);
            let bh = y1.saturating_sub(y0);
            if !(58..=660).contains(&bh) {
                continue;
            }

            // Cursor Y must align closely with the tooltip's vertical span (rejects top-of-screen
            // Mods UI boxes like FUSION / TRANSMUTE / SELL / DISSOLVE above the mod grid)
            if cy < (y0 as f64) - 28.0 || cy > (y1 as f64) + 28.0 {
                continue;
            }

            // Refine exact top & bottom horizontal border lines near y0 and y1
            let top_lo = y0.saturating_sub(8).max(1);
            let top_hi = (y0 + 12).min(y1.saturating_sub(36));
            let mut best_y0 = y0;
            let mut best_top_f = 0.0_f64;
            for yy in top_lo..=top_hi {
                let f = h_border_frac(yy, x0 + 6, x1.saturating_sub(6));
                if f > best_top_f {
                    best_top_f = f;
                    best_y0 = yy;
                }
            }
            if best_top_f < 0.55 {
                continue;
            }

            // Tall blueprint tooltips (~560px tall at 1440p) frequently extend past the bottom of
            // the 680px capture frame; accept a bottom-clipped tooltip when its vertical borders
            // run all the way to the bottom edge of the frame.
            let bottom_clipped = y1 >= h.saturating_sub(18);
            let mut best_y1 = if bottom_clipped {
                h.saturating_sub(2)
            } else {
                y1
            };
            let mut best_bot_f = if bottom_clipped { 0.72_f64 } else { 0.0_f64 };
            if !bottom_clipped {
                let bot_lo = y1.saturating_sub(12).max(best_y0 + 56);
                let bot_hi = (y1 + 8).min(h.saturating_sub(2));
                for yy in bot_lo..=bot_hi {
                    let f = h_border_frac(yy, x0 + 6, x1.saturating_sub(6));
                    if f > best_bot_f {
                        best_bot_f = f;
                        best_y1 = yy;
                    }
                }
                if best_bot_f < 0.48 {
                    continue;
                }
            }

            let final_h = best_y1.saturating_sub(best_y0);
            if final_h < 58 {
                continue;
            }

            // Confirm crisp left & right vertical borders along [best_y0..best_y1]
            let lf = v_border_frac(x0, best_y0 + 4, best_y1.saturating_sub(4));
            let rf = v_border_frac(x1, best_y0 + 4, best_y1.saturating_sub(4));
            if lf < 0.62 || rf < 0.62 {
                continue;
            }

            // Real Inventory tooltips have thin neutral grey borders, NEVER vivid purple Riven filigree,
            // NEVER glowing silver/white Primed mod frames, and NEVER cyan mod-rank pips along the bottom!
            let p_l = purple_sat.frac(x0.saturating_sub(8), best_y0, (x0 + 4).min(w), best_y1);
            let p_r = purple_sat.frac(x1.saturating_sub(4), best_y0, (x1 + 8).min(w), best_y1);
            let p_t = purple_sat.frac(x0, best_y0.saturating_sub(8), x1, (best_y0 + 4).min(h));
            if (p_l + p_r + p_t) / 3.0 >= 0.05 {
                continue;
            }
            let g_l = glow_frame_sat.frac(x0.saturating_sub(3), best_y0, (x0 + 3).min(w), best_y1);
            let g_r = glow_frame_sat.frac(x1.saturating_sub(3), best_y0, (x1 + 3).min(w), best_y1);
            let g_t = glow_frame_sat.frac(x0, best_y0.saturating_sub(3), x1, (best_y0 + 3).min(h));
            if (g_l + g_r + g_t) / 3.0 >= 0.22 {
                continue;
            }
            let bot_pip_frac = cyan_pip_sat.frac(
                x0,
                best_y1.saturating_sub(14),
                x1,
                (best_y1 + 10).min(h),
            );
            if bot_pip_frac >= 0.025 {
                continue;
            }

            // Confirm solid dark tooltip interior + bright ALL-CAPS white header in the top band
            let ix0 = x0 + 4;
            let ix1 = x1.saturating_sub(4);
            let iy0 = best_y0 + 4;
            let iy1 = best_y1.saturating_sub(4);
            let dark_all = dark_sat.frac(ix0, iy0, ix1, iy1);
            if dark_all < 0.44 {
                continue;
            }

            let head_h = ((bw as f64) * 0.28).round().clamp(22.0, 96.0) as usize;
            let head_y1 = (iy0 + head_h).min(iy1);
            let dark_head = dark_sat.frac(ix0, iy0, ix1, head_y1);
            let white_head = white_sat.frac(ix0, iy0, ix1, head_y1);
            if dark_head < 0.46 || !(0.012..=0.48).contains(&white_head) {
                continue;
            }

            // Reject hollow grid tiles: an inventory grid tile has bright 3D item art filling its upper-middle,
            // whereas a tooltip is dark across its entire interior width (including the right-hand padding!).
            let right_pad_x0 = x0 + ((bw as f64) * 0.72) as usize;
            let right_pad_dark = dark_sat.frac(right_pad_x0, iy0, ix1, iy1);
            if right_pad_dark < 0.48 {
                continue;
            }

            let gap = if is_right_adjacent {
                right_side_gap.abs()
            } else {
                left_side_gap.abs()
            };
            let border_avg = (lf + rf + best_top_f + best_bot_f) * 0.25;
            let score = border_avg * 2.2
                + dark_all * 1.4
                + right_pad_dark * 0.8
                + (white_head.min(0.18) * 3.0)
                - (gap / 240.0);

            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((
                    score,
                    PixelRect {
                        x: x0 as f64,
                        y: best_y0 as f64,
                        w: bw as f64,
                        h: final_h as f64,
                    },
                ));
            }
        }
    }

    best.map(|(_, rect)| rect)
}
