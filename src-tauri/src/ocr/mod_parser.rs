use crate::market::{CachedRivenAttribute, CachedRivenWeapon};
use crate::ocr::{parse_riven_card, ParsedRiven};
use crate::platform::{OcrLine, OcrResult};

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PixelRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedStat {
    pub value: f64,
    pub positive: bool,
    /// True when OCR explicitly read a `+`, `-`, or `x` prefix on this stat line;
    /// false when the leading sign was clipped so `riven_parser` can infer polarity from the Riven name.
    #[serde(skip)]
    pub sign_explicit: bool,
    pub unit: Option<String>,
    pub raw_label: String,
    /// Matched Warframe.market Riven attribute slug (e.g. `"critical_damage"`), if recognized.
    pub riven_attr_slug: Option<String>,
    pub riven_attr_name: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedModCard {
    /// Best reconstructed title lines located directly above the card's body/stat block
    /// inside the hovered card's own horizontal column.
    pub title_lines: Vec<String>,
    /// Structured `+` / `-` / `x` stat lines (with wrapped continuations merged & glyph-repaired).
    pub stats: Vec<ParsedStat>,
    /// Extra non-numeric description lines (e.g. "On Weak Point Hit:", "Melee kills...").
    pub description_lines: Vec<String>,
    /// Bottom category / weapon pill (e.g. "MELEE", "SHOTGUN", "PISTOL", "FURAX").
    pub category: Option<String>,
    /// Horizontal center X (in 1x cropped frame px) of the hovered card column.
    pub card_center_x: Option<f64>,
    /// Bounding box of the `MR XX` footer or bottom category pill (anchor for Cyan Rank-Pip Reader).
    pub footer_rect: Option<PixelRect>,
    /// Exact mod rank read directly from the lit cyan rank pips below the footer (`0..=8` or `0..=10`).
    pub detected_rank: Option<u32>,
    /// True if the card was recognized as a Riven mod (via Layer 1 Name + Layer 2 OCR).
    pub is_riven: bool,
    pub riven: Option<ParsedRiven>,
}

const KNOWN_CATEGORIES: &[&str] = &[
    "WARFRAME",
    "PRIMARY",
    "RIFLE",
    "SHOTGUN",
    "SNIPER",
    "BOW",
    "SECONDARY",
    "PISTOL",
    "MELEE",
    "ARCHWING",
    "ARCHGUN",
    "ARCHMELEE",
    "COMPANION",
    "SENTINEL",
    "BEAST",
    "KUBROW",
    "KAVAT",
    "ROBOTIC",
    "K-DRIVE",
    "NECRAMECH",
    "PARAZON",
    "AURA",
    "STANCE",
    "EXILUS",
    "RAILJACK",
    "KITGUN",
    "ZAW",
    // Weapon-specific Amalgam categories
    "ARGONAK",
    "DAIKYU",
    "FURAX",
    "JAVLOK",
    "RIPKAS",
];

/// Normalizes Warframe OCR typography quirks (ported from RivenLens `parser.py`):
/// - Unicode minus/dashes (`−`, `–`, `—`, `‐`) -> `-`
/// - Multiplication symbols (`×`, `✕`, `⨯`) -> `x`
/// - Fullwidth percent (`％`) and `0/0` / `O/O` misreads -> `%`
/// - `x l.35` / `x I.35` -> `x1.35`
pub fn clean_warframe_text(raw: &str) -> String {
    let mut s = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '−' | '–' | '—' | '‐' | '‑' | '﹣' => s.push('-'),
            '’' | '‘' => s.push('\''),
            '％' => s.push('%'),
            '×' | '✕' | '⨯' => s.push('x'),
            _ => s.push(ch),
        }
    }

    // Repair `0/0` or `O/O` misread percent glyph
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut fixed = collapsed
        .replace("0/0", "%")
        .replace("O/O", "%")
        .replace("o/o", "%")
        .replace("0 / 0", "%");

    // Repair `xI.` / `xl.` / `x|.` -> `x1.` and `xO.` / `xo.` -> `x0.` on faction multipliers
    for bad in ["xl.", "xI.", "x|.", "x l.", "x I.", "x |.", "Xl.", "XI."] {
        if fixed.contains(bad) {
            fixed = fixed.replace(bad, "x1.");
        }
    }
    for bad in ["xO.", "xo.", "x O.", "x o.", "XO.", "Xo."] {
        if fixed.contains(bad) {
            fixed = fixed.replace(bad, "x0.");
        }
    }

    fixed
}

/// Joins wrapped Warframe title lines cleanly:
/// If line 1 ends with `-` (e.g. `Ack & Brunt Cari-` + `cronitis`), join with NO space!
pub fn join_title_lines(lines: &[String]) -> String {
    let mut out = String::new();
    for line in lines {
        let t = clean_warframe_text(line);
        if t.is_empty() {
            continue;
        }
        if out.is_empty() {
            out.push_str(&t);
        } else if out.ends_with('-') {
            out.push_str(&t);
        } else {
            out.push(' ');
            out.push_str(&t);
        }
    }
    out
}

fn is_mr_footer_line(text: &str) -> bool {
    let clean = clean_warframe_text(text);
    let upper = clean.trim().to_uppercase();
    let trimmed = upper.trim_start_matches(|c: char| !c.is_alphanumeric());
    if let Some(rest) = trimmed.strip_prefix("MR") {
        let after = rest.trim_start();
        let digits: String = after
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, 'I' | 'O' | 'l'))
            .collect();
        !digits.is_empty() && digits.len() <= 2
    } else {
        false
    }
}

fn is_condition_header_line(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    lower.ends_with(':')
        || lower.starts_with("on ")
        || lower.starts_with("while ")
        || lower.starts_with("when ")
        || lower.starts_with("heavy attacks")
        || lower.starts_with("melee kills")
        || lower.starts_with("stacks up")
}

/// Strips parenthetical Warframe multiplier notes like `(x2 for Heavy Attacks)` or `(2x for Bows)`
/// and leading element/IPS icon OCR noise (`Y Puncture`, `YPuncture`, `Z Toxin`).
pub use super::stat_parser::{finalize_stat, match_riven_attribute, parse_stat_start};
use super::stat_parser::{is_cohesive_riven_attr_extension, sanitize_trait_label};

fn is_noise_ui_line(text: &str) -> bool {
    let upper = text.trim().to_uppercase();
    // Preserve 1-2 digit integers (e.g. Riven reroll counters `4`, `25`, `46` on the MR footer row)
    let is_pure_digits = !upper.is_empty() && upper.chars().all(|c| c.is_ascii_digit());
    upper.starts_with("SEARCH")
        || upper.starts_with("TOTAL:")
        || upper.starts_with("DUPLICATES")
        || upper.starts_with("RIVEN CAPACITY")
        || upper.starts_with("SELECT ")
        || (upper.len() <= 2 && !is_pure_digits)
}

struct ColumnCluster<'a> {
    lines: Vec<&'a OcrLine>,
    center_x: f64,
}

/// Groups OCR lines into vertically aligned card columns, then selects ONLY the single expanded
/// hovered card whose full card rectangle (including the artwork above the title) contains the cursor.
fn select_hovered_card_column<'a>(
    valid_lines: &[&'a OcrLine],
    cursor_x: f64,
    cursor_y: f64,
) -> Option<(Vec<&'a OcrLine>, f64)> {
    let mut raw_clusters: Vec<Vec<&'a OcrLine>> = Vec::new();
    let mut by_x: Vec<&'a OcrLine> = valid_lines.to_vec();
    by_x.sort_by(|a, b| {
        a.center_x
            .partial_cmp(&b.center_x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for line in by_x {
        let mut placed = false;
        for cl in &mut raw_clusters {
            let avg_x = cl.iter().map(|l| l.center_x).sum::<f64>() / (cl.len() as f64);
            if (line.center_x - avg_x).abs() <= 92.0 {
                cl.push(line);
                placed = true;
                break;
            }
        }
        if !placed {
            raw_clusters.push(vec![line]);
        }
    }

    let mut best_cluster: Option<(f64, ColumnCluster<'a>)> = None;

    for mut cl_lines in raw_clusters {
        cl_lines.sort_by(|a, b| {
            a.center_y
                .partial_cmp(&b.center_y)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let center_x = cl_lines.iter().map(|l| l.center_x).sum::<f64>() / (cl_lines.len() as f64);
        let min_y = cl_lines.first().map(|l| l.center_y).unwrap_or(0.0);
        let max_y = cl_lines.last().map(|l| l.center_y).unwrap_or(0.0);

        // Cursor MUST lie inside this card's expanded rectangle (artwork ~260px above title
        // down to ~90px below footer/pips, ±175px horizontal half-width).
        let dx = (cursor_x - center_x).abs();
        let in_card_x = dx <= 175.0;
        let in_card_y = cursor_y >= (min_y - 260.0) && cursor_y <= (max_y + 90.0);
        if !in_card_x || !in_card_y {
            continue;
        }

        let stat_count = cl_lines
            .iter()
            .filter(|l| parse_stat_start(&l.text).is_some())
            .count();
        let has_category = cl_lines
            .iter()
            .any(|l| KNOWN_CATEGORIES.contains(&l.text.trim().to_uppercase().as_str()));
        let has_mr_footer = cl_lines.iter().any(|l| is_mr_footer_line(&l.text));
        let has_hyphen_riven = cl_lines.iter().any(|l| {
            l.text
                .split_whitespace()
                .any(|tok| tok.contains('-') && tok.len() >= 6)
        });

        let is_expanded = stat_count >= 1 || has_category || has_mr_footer || cl_lines.len() >= 3;
        if !is_expanded {
            continue;
        }

        let score = (stat_count as f64) * 55.0
            + if has_category { 45.0 } else { 0.0 }
            + if has_mr_footer { 50.0 } else { 0.0 }
            + if has_hyphen_riven { 35.0 } else { 0.0 }
            + (cl_lines.len().min(10) as f64) * 9.0
            - (dx * 0.25);

        if best_cluster.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best_cluster = Some((
                score,
                ColumnCluster {
                    lines: cl_lines,
                    center_x,
                },
            ));
        }
    }

    best_cluster.map(|(_, c)| (c.lines, c.center_x))
}

/// Merges OCR boxes that sit on the SAME visual horizontal row (e.g., `+92.5%` + `[Toxin icon]` + `Toxin`,
/// or `MR 10` + `46`) strictly left-to-right so 1px vertical jitter never scrambles stat values & labels.
fn merge_same_row_lines(mut raw_lines: Vec<&OcrLine>) -> Vec<OcrLine> {
    raw_lines.sort_by(|a, b| {
        a.center_y
            .partial_cmp(&b.center_y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.min_x
                    .partial_cmp(&b.min_x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let mut rows: Vec<Vec<&OcrLine>> = Vec::new();
    for line in raw_lines {
        let mut placed = false;
        if let Some(last_row) = rows.last_mut() {
            let avg_y =
                last_row.iter().map(|l| l.center_y).sum::<f64>() / (last_row.len() as f64);
            let avg_h = last_row
                .iter()
                .map(|l| (l.max_y - l.min_y).max(10.0))
                .sum::<f64>()
                / (last_row.len() as f64);
            let row_tol = (avg_h * 0.52).clamp(6.0, 11.0);
            if (line.center_y - avg_y).abs() <= row_tol {
                last_row.push(line);
                placed = true;
            }
        }
        if !placed {
            rows.push(vec![line]);
        }
    }

    let mut merged = Vec::with_capacity(rows.len());
    for mut row in rows {
        row.sort_by(|a, b| {
            a.min_x
                .partial_cmp(&b.min_x)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if row.len() == 1 {
            merged.push(row[0].clone());
            continue;
        }
        let mut text = String::new();
        let mut min_x = f64::MAX;
        let mut max_x = f64::MIN;
        let mut min_y = f64::MAX;
        let mut max_y = f64::MIN;
        let mut distance_px = f64::MAX;
        for seg in row {
            let t = seg.text.trim();
            if t.is_empty() {
                continue;
            }
            if !text.is_empty() && !text.ends_with('-') {
                text.push(' ');
            }
            text.push_str(t);
            min_x = min_x.min(seg.min_x);
            max_x = max_x.max(seg.max_x);
            min_y = min_y.min(seg.min_y);
            max_y = max_y.max(seg.max_y);
            distance_px = distance_px.min(seg.distance_px);
        }
        if !text.is_empty() {
            merged.push(OcrLine {
                text,
                distance_px,
                min_x,
                max_x,
                min_y,
                max_y,
                center_x: (min_x + max_x) * 0.5,
                center_y: (min_y + max_y) * 0.5,
            });
        }
    }
    merged
}

/// Isolates the SINGLE hovered Warframe mod/Riven card (or parses ALL lines directly when
/// `pre_cropped_box` was already isolated by `card_detector::detect_hovered_mod_box`), merges
/// same-row split fragments & wrapped multi-line stats & hyphenated Riven titles, repairs
/// Warframe OCR glyph bugs, captures the footer anchor for rank-pip reading, and runs the 2-layer Riven parser.
pub fn parse_mod_card(
    ocr: &OcrResult,
    riven_weapons: &[CachedRivenWeapon],
    riven_attrs: &[CachedRivenAttribute],
    pre_cropped_center_x: Option<f64>,
    is_riven_border: bool,
) -> Option<ParsedModCard> {
    let valid_lines: Vec<&OcrLine> = ocr
        .lines
        .iter()
        .filter(|l| !is_noise_ui_line(&l.text))
        .collect();

    if valid_lines.is_empty() {
        return None;
    }

    let (raw_card_lines, card_center_x) = if let Some(cx) = pre_cropped_center_x {
        // Guard against neighbor-card text bleeding into the far left/right edge of a wide
        // detected box (e.g. `Braton C` at x:604 next to `Boar Deci-satilox` at x:438).
        let mut stat_xs: Vec<f64> = valid_lines
            .iter()
            .filter(|l| parse_stat_start(&l.text).is_some())
            .map(|l| l.center_x)
            .collect();
        let anchor_x = if stat_xs.len() >= 2 {
            stat_xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            stat_xs[stat_xs.len() / 2]
        } else {
            cx
        };
        let filtered: Vec<&OcrLine> = valid_lines
            .iter()
            .copied()
            .filter(|l| (l.center_x - anchor_x).abs() <= 105.0)
            .collect();
        let chosen = if filtered.is_empty() {
            valid_lines
        } else {
            filtered
        };
        (chosen, Some(anchor_x))
    } else {
        match select_hovered_card_column(&valid_lines, ocr.cursor_x, ocr.cursor_y) {
            Some((cl, cx)) => (cl, Some(cx)),
            None => return None,
        }
    };

    let card_lines = merge_same_row_lines(raw_card_lines);

    // Identify where the first stat line begins
    let first_stat_y = card_lines
        .iter()
        .find(|l| parse_stat_start(&l.text).is_some())
        .map(|l| l.center_y);

    // Walk up past condition headers ("On Weak Point Hit:", "On Kill:") to find `body_top_y`
    let mut body_top_y = first_stat_y;
    if let Some(mut top_y) = body_top_y {
        for line in card_lines.iter().rev() {
            if line.center_y < top_y - 2.0
                && (top_y - line.center_y) <= 44.0
                && is_condition_header_line(&line.text)
            {
                top_y = line.center_y;
            }
        }
        body_top_y = Some(top_y);
    }

    // Parse title lines (strictly above `body_top_y`), wrapped multi-line stats, descriptions,
    // category pill, and `MR XX` footer bounding box!
    let mut title_lines: Vec<String> = Vec::new();
    let mut stats: Vec<ParsedStat> = Vec::new();
    let mut pending_stat: Option<ParsedStat> = None;
    let mut description_lines: Vec<String> = Vec::new();
    let mut category: Option<String> = None;
    let mut footer_rect: Option<PixelRect> = None;

    for line in &card_lines {
        let cleaned = clean_warframe_text(&line.text);
        let trimmed = cleaned.trim();
        let upper = trimmed.to_uppercase();

        // Title zone (above body_top_y)
        if let Some(top_y) = body_top_y {
            if line.center_y < top_y - 3.0 {
                if (top_y - line.center_y) <= 115.0 {
                    let alpha_count = trimmed.chars().filter(|c| c.is_alphabetic()).count();
                    let starts_like_garbled_stat = trimmed
                        .chars()
                        .next()
                        .map(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
                        .unwrap_or(false)
                        && match_riven_attribute(trimmed, riven_attrs).is_some();
                    if alpha_count >= 3
                        && !is_condition_header_line(trimmed)
                        && !starts_like_garbled_stat
                    {
                        title_lines.push(trimmed.to_string());
                    }
                }
                continue;
            }
        }

        // MR footer (Riven card bottom row: `MR 14   ↻ 3`)
        if is_mr_footer_line(trimmed) {
            if let Some(st) = pending_stat.take().and_then(|s| finalize_stat(s, riven_attrs)) {
                stats.push(st);
            }
            footer_rect = Some(PixelRect {
                x: line.min_x,
                y: line.min_y,
                w: (line.max_x - line.min_x).max(1.0),
                h: (line.max_y - line.min_y).max(1.0),
            });
            break;
        }

        // Category pill (regular mod bottom pill: `RIFLE`, `PISTOL`, `MELEE`, `FURAX`, etc.)
        if KNOWN_CATEGORIES.contains(&upper.as_str()) {
            if let Some(st) = pending_stat.take().and_then(|s| finalize_stat(s, riven_attrs)) {
                stats.push(st);
            }
            category = Some(upper);
            if footer_rect.is_none() {
                footer_rect = Some(PixelRect {
                    x: line.min_x,
                    y: line.min_y,
                    w: (line.max_x - line.min_x).max(1.0),
                    h: (line.max_y - line.min_y).max(1.0),
                });
            }
            continue;
        }

        // New `+` / `-` / `x` stat line
        if let Some(new_stat) = parse_stat_start(trimmed) {
            if let Some(st) = pending_stat.take().and_then(|s| finalize_stat(s, riven_attrs)) {
                stats.push(st);
            }
            pending_stat = Some(new_stat);
            continue;
        }

        // Condition header inside body (e.g., "On Weak Point Kill:" on Galvanized Scope)
        if is_condition_header_line(trimmed) {
            if let Some(st) = pending_stat.take().and_then(|s| finalize_stat(s, riven_attrs)) {
                stats.push(st);
            }
            description_lines.push(trimmed.to_string());
            continue;
        }

        // Wrapped continuation line of the current pending stat!
        // (e.g. "+145.2% Critical" + "Chance (x2 for Heavy" + "Attacks)" or "+276.1% Weak Point" + "Damage")
        if let Some(ref mut cur) = pending_stat {
            // Skip orphan closing parenthetical tail lines like `"Bows)"` / `"Bows"` or `"Attacks)"`
            // whose opening `"(x2 for"` was already stripped on the previous line!
            let lower_t = trimmed.to_lowercase();
            if (trimmed.ends_with(')') && !trimmed.contains('('))
                || matches!(
                    lower_t.as_str(),
                    "bows" | "bows)" | "attacks" | "attacks)" | "heavy attacks" | "heavy attacks)"
                )
            {
                continue;
            }
            let no_parens = sanitize_trait_label(trimmed);
            let looks_like_separate_numeric_stat = no_parens.contains('%')
                || no_parens
                    .as_bytes()
                    .windows(2)
                    .any(|w| matches!(w[0], b'+' | b'-') && w[1].is_ascii_digit());

            if !looks_like_separate_numeric_stat {
                let combined = if cur.raw_label.is_empty() {
                    trimmed.to_string()
                } else {
                    format!("{} {}", cur.raw_label, trimmed)
                };
                let is_continuation = cur.raw_label.is_empty()
                    || trimmed.starts_with('(')
                    || match_riven_attribute(&cur.raw_label, riven_attrs).is_none()
                    || is_cohesive_riven_attr_extension(&combined, riven_attrs)
                    || lower_t.starts_with("to ")
                    || lower_t.starts_with("on ")
                    || lower_t.starts_with("for ")
                    || lower_t.starts_with("when ");

                if is_continuation && trimmed.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
                    cur.raw_label = combined;
                    continue;
                }
            }
        }

        // Otherwise, store as a description line
        if trimmed.chars().filter(|c| c.is_alphabetic()).count() >= 4 {
            description_lines.push(trimmed.to_string());
        }
    }

    if let Some(st) = pending_stat.take().and_then(|s| finalize_stat(s, riven_attrs)) {
        stats.push(st);
    }

    // Fallback titles when card had no `+` stats
    if title_lines.is_empty() && body_top_y.is_none() {
        for line in card_lines.iter().take(2) {
            let trimmed = clean_warframe_text(&line.text);
            if trimmed.chars().filter(|c| c.is_alphabetic()).count() >= 3
                && !KNOWN_CATEGORIES.contains(&trimmed.to_uppercase().as_str())
            {
                title_lines.push(trimmed);
            }
        }
    }

    let all_card_texts: Vec<String> = card_lines.iter().map(|l| l.text.clone()).collect();
    let riven = parse_riven_card(
        &title_lines,
        &all_card_texts,
        &stats,
        riven_weapons,
        riven_attrs,
        is_riven_border,
    );
    let is_riven = riven.is_some();

    if title_lines.is_empty() && stats.is_empty() && description_lines.is_empty() && !is_riven {
        return None;
    }

    Some(ParsedModCard {
        title_lines,
        stats,
        description_lines,
        category,
        card_center_x,
        footer_rect,
        detected_rank: None,
        is_riven,
        riven,
    })
}
