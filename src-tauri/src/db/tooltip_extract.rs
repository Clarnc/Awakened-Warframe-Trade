use crate::platform::OcrLine;
use super::cache::clean_ocr_text;

fn is_credit_price_line(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 4 || t.len() > 12 {
        return false;
    }
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let has_sep = t.contains(',') || t.contains('.');
    digits >= 4
        && has_sep
        && t.chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.' || c.is_whitespace())
}

fn is_mostly_uppercase_title(s: &str) -> bool {
    let mut upper = 0usize;
    let mut alpha = 0usize;
    for ch in s.chars() {
        if ch.is_ascii_alphabetic() {
            alpha += 1;
            if ch.is_ascii_uppercase() {
                upper += 1;
            }
        }
    }
    alpha >= 3 && upper * 4 >= alpha * 3
}

pub(super) fn strip_tooltip_header_badges(s: &str) -> String {
    let mut cleaned = clean_ocr_text(s);
    // Blueprint tooltip headers often render `â™¦â™¦ [Tab]` on the right end of the title line
    // (e.g. `AKLEX PRIME BLUEPRINT â™¦â™¦ Tab`, `LIMBO PRIME BLUEPRINT Tab`).
    loop {
        let trimmed = cleaned.trim_end();
        let low = trimmed.to_lowercase();
        if low.ends_with(" tab") {
            cleaned = trimmed[..trimmed.len() - 4].trim_end().to_string();
        } else if low.ends_with(" o tab") || low.ends_with(" + tab") {
            cleaned = trimmed[..trimmed.len() - 6].trim_end().to_string();
        } else if let Some(last_tok) = trimmed.split_whitespace().last() {
            if last_tok.len() <= 2
                && last_tok
                    .chars()
                    .all(|c| !c.is_ascii_alphabetic() || matches!(c, 'o' | 'O' | 'I' | 'l'))
                && trimmed.split_whitespace().count() >= 3
            {
                let cut = trimmed.len().saturating_sub(last_tok.len());
                cleaned = trimmed[..cut].trim_end().to_string();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    cleaned
}

fn is_inventory_ui_chrome(low: &str) -> bool {
    matches!(
        low,
        "preview"
            | "prime parts"
            | "owned"
            | "search"
            | "total"
            | "sell items"
            | "inventory"
            | "inventory sell"
            | "tab"
            | "credits"
            | "mastered"
            | "only sellable"
            | "exit"
    )
}

/// Extracts the topmost 1-2 ALL-CAPS header lines from an already-cropped Inventory tooltip box
/// (even when the crop only includes the upper ~100-150px above `Ducats` / `PREVIEW`).
pub fn extract_cropped_tooltip_top_title(lines: &[OcrLine]) -> Option<Vec<String>> {
    let mut sorted: Vec<&OcrLine> = lines.iter().collect();
    sorted.sort_by(|a, b| {
        a.center_y
            .partial_cmp(&b.center_y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.min_x
                    .partial_cmp(&b.min_x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let mut picked: Vec<(&OcrLine, String)> = Vec::new();
    for l in sorted {
        let stripped = strip_tooltip_header_badges(&l.text);
        if stripped.len() < 3 {
            continue;
        }
        let low = stripped.to_lowercase();
        if is_credit_price_line(&l.text)
            || low == "mastered"
            || low.ends_with("crafted")
            || low.contains("can be exchanged for")
            || low.contains("ducat")
            || low.contains("component of")
            || low.contains("weapon-crafting")
        {
            if !picked.is_empty() {
                break;
            }
            continue;
        }
        if is_inventory_ui_chrome(&low) || !is_mostly_uppercase_title(&stripped) {
            if !picked.is_empty() {
                break;
            }
            continue;
        }
        if let Some((first_l, _)) = picked.first() {
            let dy = l.center_y - first_l.center_y;
            if dy > 52.0 || (l.min_x - first_l.min_x).abs() > 55.0 {
                break;
            }
        }
        picked.push((l, stripped));
        if picked.len() >= 2 {
            break;
        }
    }

    if picked.is_empty() {
        None
    } else {
        Some(picked.into_iter().map(|(_, s)| s).collect())
    }
}

/// Extracts the 1-2 ALL-CAPS header lines from a Warframe Inventory / Prime Parts / Foundry
/// popup tooltip (e.g. `EQUINOX PRIME NEUROPTICS` + `BLUEPRINT`, `AKARIUS PRIME BLUEPRINT`,
/// `FANG PRIME BLADE`), anchored directly above the tooltip's credit/description/Ducats/PREVIEW
/// body so surrounding grid tiles and crafting ingredients lower in the tooltip are completely ignored.
pub fn extract_inventory_tooltip_title(lines: &[OcrLine]) -> Option<Vec<String>> {
    let mut strong_anchors: Vec<&OcrLine> = Vec::new();
    let mut left_anchors: Vec<&OcrLine> = Vec::new();

    for l in lines {
        let low = clean_ocr_text(&l.text).to_lowercase();
        if low.len() < 5 {
            continue;
        }
        let is_preview = low == "preview" || low.ends_with(" preview");
        let is_left_body = low.contains("can be exchanged for")
            || low.contains("ducat")
            || low.contains("component of the")
            || low.contains("weapon-crafting")
            || low.contains("weapon crafting")
            || low == "mastered";

        if is_left_body {
            strong_anchors.push(l);
            left_anchors.push(l);
        } else if is_preview {
            strong_anchors.push(l);
        }
    }

    if strong_anchors.is_empty() {
        return None;
    }

    let left_edge = if !left_anchors.is_empty() {
        left_anchors
            .iter()
            .map(|l| l.min_x)
            .fold(f64::INFINITY, f64::min)
    } else {
        let preview_max_x = strong_anchors
            .iter()
            .map(|l| l.max_x)
            .fold(f64::NEG_INFINITY, f64::max);
        (preview_max_x - 340.0).max(0.0)
    };

    let tooltip_x0 = (left_edge - 36.0).max(0.0);
    let anchor_max_x = strong_anchors
        .iter()
        .map(|l| l.max_x)
        .fold(f64::NEG_INFINITY, f64::max);
    let tooltip_x1 = anchor_max_x.max(left_edge + 240.0) + 48.0;

    let strongest_top_y = strong_anchors
        .iter()
        .map(|l| l.min_y)
        .fold(f64::INFINITY, f64::min);

    // Find the top of the tooltip body (credit price like `3,500`, `Mastered`, `2 Crafted`, or
    // the topmost strong anchor itself) inside the tooltip column.
    let mut body_top_y = strongest_top_y;
    for l in lines {
        if l.min_x < tooltip_x0 - 10.0 || l.max_x > tooltip_x1 + 25.0 {
            continue;
        }
        if l.min_y >= strongest_top_y || strongest_top_y - l.min_y > 260.0 {
            continue;
        }
        let low = clean_ocr_text(&l.text).to_lowercase();
        let is_body_meta = is_credit_price_line(&l.text)
            || low.ends_with("crafted")
            || low == "mastered"
            || low.contains("wield a ")
            || low.contains("component of")
            || low.contains("blueprint for");
        if is_body_meta && l.min_y < body_top_y {
            body_top_y = l.min_y;
        }
    }

    // Collect ALL-CAPS header candidates strictly inside the tooltip column and directly above `body_top_y`
    let mut hdr_cands: Vec<(&OcrLine, String)> = Vec::new();
    for l in lines {
        if l.center_y >= body_top_y + 4.0 {
            continue;
        }
        let above_dist = body_top_y - l.center_y;
        if above_dist > 165.0 {
            continue;
        }
        if l.min_x < tooltip_x0 - 12.0
            || l.min_x > left_edge + 75.0
            || l.max_x > tooltip_x1 + 30.0
        {
            continue;
        }
        let cleaned = strip_tooltip_header_badges(&l.text);
        if cleaned.len() < 3 || !is_mostly_uppercase_title(&cleaned) {
            continue;
        }
        let low = cleaned.to_lowercase();
        if is_inventory_ui_chrome(&low) {
            continue;
        }
        hdr_cands.push((l, cleaned));
    }

    if hdr_cands.is_empty() {
        return None;
    }

    hdr_cands.sort_by(|a, b| {
        a.0.center_y
            .partial_cmp(&b.0.center_y)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Walk upward from the bottom-most ALL-CAPS line immediately above `body_top_y` (max 2 lines)
    let mut picked: Vec<(&OcrLine, String)> = vec![hdr_cands.pop().unwrap()];
    while let Some((prev_l, prev_txt)) = hdr_cands.pop() {
        let (cur_l, _) = picked[0];
        let dy = cur_l.center_y - prev_l.center_y;
        if dy > 2.0 && dy <= 52.0 && (cur_l.min_x - prev_l.min_x).abs() <= 55.0 {
            picked.insert(0, (prev_l, prev_txt));
            if picked.len() >= 2 {
                break;
            }
        } else {
            break;
        }
    }

    Some(picked.into_iter().map(|(_, s)| s).collect())
}
