use strsim::{jaro_winkler, normalized_levenshtein};

use crate::platform::OcrLine;

use super::cache::{clean_ocr_text, contains_word_boundary, ItemCache};
use super::models::{CacheError, RelicRewardMatch};

/// Splits a Prime item name around the word `"prime"` (or close OCR typo like `"prirne"` / `"prlme"`),
/// returning `(base_prefix, part_suffix)`. Separating the base name from `"prime blueprint"` prevents
/// the 16-char shared suffix from swamping Jaro-Winkler and confusing e.g. `Paris` with `Wisp`.
fn split_prime_parts(lower: &str) -> Option<(String, String)> {
    let words: Vec<&str> = lower.split_whitespace().collect();
    let prime_idx = words.iter().position(|&w| {
        w == "prime" || (w.len() >= 4 && w.len() <= 6 && normalized_levenshtein(w, "prime") >= 0.75)
    })?;
    if prime_idx == 0 {
        return None;
    }
    let prefix = words[..prime_idx].join(" ");
    let suffix = words[prime_idx + 1..].join(" ");
    Some((prefix, suffix))
}

fn score_prime_fuzzy_match(
    cand_lower: &str,
    cand_pre: &str,
    cand_suf: &str,
    item_lower: &str,
    item_pre: &str,
    item_suf: &str,
) -> Option<f64> {
    let pre_jw = jaro_winkler(cand_pre, item_pre);
    let pre_lev = normalized_levenshtein(cand_pre, item_pre);
    let pre_max_len = cand_pre.len().max(item_pre.len());
    let (min_pre_lev, min_pre_jw) = if pre_max_len <= 5 {
        (0.60, 0.78)
    } else {
        (0.68, 0.80)
    };
    if pre_lev < min_pre_lev || pre_jw < min_pre_jw {
        return None;
    }

    let suf_sim = if cand_suf.is_empty() && item_suf.is_empty() {
        1.0
    } else if cand_suf.is_empty() || item_suf.is_empty() {
        return None;
    } else {
        let mut best_suf = (jaro_winkler(cand_suf, item_suf) + normalized_levenshtein(cand_suf, item_suf)) * 0.5;
        let mut best_jw = jaro_winkler(cand_suf, item_suf);
        let mut best_lev = normalized_levenshtein(cand_suf, item_suf);
        if let Some(stripped) = item_suf.strip_suffix(" blueprint") {
            let s_jw = jaro_winkler(cand_suf, stripped);
            let s_lev = normalized_levenshtein(cand_suf, stripped);
            let s_avg = (s_jw + s_lev) * 0.5 * 0.97;
            if s_avg > best_suf {
                best_suf = s_avg;
                best_jw = s_jw;
                best_lev = s_lev;
            }
        }
        if best_jw < 0.78 || best_lev < 0.65 {
            return None;
        }
        best_suf
    };

    let pre_sim = (pre_jw + pre_lev) * 0.5;
    let full_jw = jaro_winkler(cand_lower, item_lower);
    let combined = 0.55 * pre_sim + 0.30 * suf_sim + 0.15 * full_jw;
    if combined >= 0.80 {
        Some(combined)
    } else {
        None
    }
}

/// Rejects Primed Mods (e.g. `Primed Polar Magazine`), Prime Sets, relics, and cosmetics.
fn is_valid_relic_reward_item(
    name_lower: &str,
    tags_json: &str,
    ducats: Option<u32>,
    max_rank: Option<u32>,
) -> bool {
    // Whole-word "prime" excludes "Primed ..." mods (`primed != prime`)
    if !name_lower.split_whitespace().any(|w| w == "prime") {
        return false;
    }
    if name_lower.ends_with(" set") || max_rank.is_some() {
        return false;
    }
    let tags_lower = tags_json.to_lowercase();
    for forbidden in [
        "\"mod\"",
        "\"set\"",
        "\"relic\"",
        "\"skin\"",
        "\"syandana\"",
        "\"scene\"",
        "\"decoration\"",
        "\"glyph\"",
        "\"arcane\"",
        "\"ayatan\"",
    ] {
        if tags_lower.contains(forbidden) {
            return false;
        }
    }
    if ducats.is_some_and(|d| d > 0) {
        return true;
    }
    const RELIC_PART_SUFFIXES: &[&str] = &[
        " blueprint",
        " chassis",
        " neuroptics",
        " systems",
        " barrel",
        " receiver",
        " stock",
        " blade",
        " handle",
        " hilt",
        " guard",
        " gauntlet",
        " grip",
        " string",
        " limb",
        " link",
        " pouch",
        " stars",
        " disc",
        " head",
        " ornament",
        " boot",
        " chain",
        " carapace",
        " cerebrum",
        " harness",
        " wings",
        " buckle",
        " band",
        " collar",
        " motor",
        " subcortex",
        " casing",
        " core",
        " pod",
    ];
    RELIC_PART_SUFFIXES
        .iter()
        .any(|suf| name_lower.ends_with(suf))
}

impl ItemCache {
    /// Matches 1-4 Void Fissure Relic Reward cards read by OCR across the center screen band.
    pub fn match_relic_reward_ocr_lines(
        &self,
        lines: &[OcrLine],
        frame_width: f64,
        own_reward_hint: Option<&str>,
    ) -> Result<Vec<RelicRewardMatch>, CacheError> {
        #[derive(Clone)]
        struct Candidate {
            lower: String,
            min_x: f64,
            max_x: f64,
            center_x: f64,
        }

        let mut cleaned_lines: Vec<(&OcrLine, String)> = Vec::new();
        for l in lines {
            let cleaned = clean_ocr_text(&l.text);
            let lower = cleaned.to_lowercase();
            if lower.len() < 4 {
                continue;
            }
            // Skip common relic-screen HUD chrome
            if lower.ends_with("owned")
                || lower.ends_with("crafted")
                || lower.contains("steel path")
                || lower.contains("steel essence")
                || lower.contains("void fissure")
                || lower.chars().all(|c| c.is_ascii_digit() || c.is_whitespace())
            {
                continue;
            }
            cleaned_lines.push((l, lower));
        }

        // Sort deterministically top-to-bottom, left-to-right so 2-line stacking always pairs top->bottom
        cleaned_lines.sort_by(|a, b| {
            a.0.center_y
                .partial_cmp(&b.0.center_y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.0.center_x
                        .partial_cmp(&b.0.center_x)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        // Build single-line + 2-line vertically stacked candidates (for wrapped Prime names like
        // `Lavos Prime Chassis` / `Blueprint`)
        let mut candidates: Vec<Candidate> = cleaned_lines
            .iter()
            .map(|(l, lower)| Candidate {
                lower: lower.clone(),
                min_x: l.min_x,
                max_x: l.max_x,
                center_x: l.center_x,
            })
            .collect();

        for i in 0..cleaned_lines.len() {
            let (l1, t1) = &cleaned_lines[i];
            for (l2, t2) in cleaned_lines.iter().skip(i + 1) {
                let dy = l2.center_y - l1.center_y;
                if dy > 2.0 && dy <= 55.0 && (l2.center_x - l1.center_x).abs() <= 85.0 {
                    candidates.push(Candidate {
                        lower: format!("{t1} {t2}"),
                        min_x: l1.min_x.min(l2.min_x),
                        max_x: l1.max_x.max(l2.max_x),
                        center_x: (l1.center_x + l2.center_x) * 0.5,
                    });
                }
            }
        }

        struct CatalogEntry {
            slug: String,
            name: String,
            name_lower: String,
            no_bp_lower: Option<String>,
            ducats: Option<u32>,
            vaulted: Option<bool>,
            thumb: Option<String>,
            is_forma: bool,
        }

        let mut catalog: Vec<CatalogEntry> = Vec::new();
        {
            let conn = self.conn.lock().expect("SQLite mutex poisoned");
            let mut stmt = conn.prepare_cached(
                "SELECT slug, name, name_lower, tags_json, ducats, max_rank, vaulted, thumb
                 FROM items
                 WHERE name_lower LIKE '%prime%'",
            )?;
            let rows = stmt.query_map([], |row| {
                let name_lower: String = row.get(2)?;
                let tags_json: String = row.get(3)?;
                let ducats: Option<u32> = row.get(4)?;
                let max_rank: Option<u32> = row.get(5)?;
                let vaulted_int: Option<i32> = row.get(6)?;
                let no_bp_lower = name_lower
                    .strip_suffix(" blueprint")
                    .map(|s| s.trim().to_string())
                    .filter(|s| s.split_whitespace().count() >= 3);
                Ok((
                    tags_json,
                    max_rank,
                    CatalogEntry {
                        slug: row.get(0)?,
                        name: row.get(1)?,
                        name_lower,
                        no_bp_lower,
                        ducats,
                        vaulted: vaulted_int.map(|v| v != 0),
                        thumb: row.get(7)?,
                        is_forma: false,
                    },
                ))
            })?;
            for (tags_json, max_rank, entry) in rows.flatten() {
                if !is_valid_relic_reward_item(
                    &entry.name_lower,
                    &tags_json,
                    entry.ducats,
                    max_rank,
                ) {
                    continue;
                }
                catalog.push(entry);
            }
        }

        // Always include Forma Blueprint (untradable common/uncommon relic drop)
        catalog.push(CatalogEntry {
            slug: "forma_blueprint".to_string(),
            name: "Forma Blueprint".to_string(),
            name_lower: "forma blueprint".to_string(),
            no_bp_lower: None,
            ducats: None,
            vaulted: None,
            thumb: None,
            is_forma: true,
        });

        let mut raw_hits: Vec<RelicRewardMatch> = Vec::new();
        for cand in &candidates {
            // 1. Check for exact or multi-item substring containment inside a single OCR line
            //    (handles adjacent cards merged onto one horizontal line like
            //     `"Daikyu Prime Blueprint Corufell Prime Stock"`!)
            let mut span_hits: Vec<(usize, usize, &CatalogEntry, f64)> = Vec::new();
            for item in &catalog {
                if cand.lower == item.name_lower {
                    span_hits.push((0, cand.lower.len(), item, 1.0));
                    continue;
                }
                if let Some(ref no_bp) = item.no_bp_lower {
                    if cand.lower == *no_bp {
                        span_hits.push((0, cand.lower.len(), item, 0.95));
                        continue;
                    }
                }
                if item.name_lower.len() >= 10 && contains_word_boundary(&cand.lower, &item.name_lower) {
                    if let Some(pos) = cand.lower.find(&item.name_lower) {
                        span_hits.push((pos, pos + item.name_lower.len(), item, 0.97));
                        continue;
                    }
                }
                if let Some(ref no_bp) = item.no_bp_lower {
                    if no_bp.len() >= 12 && contains_word_boundary(&cand.lower, no_bp) {
                        if let Some(pos) = cand.lower.find(no_bp.as_str()) {
                            span_hits.push((pos, pos + no_bp.len(), item, 0.93));
                        }
                    }
                }
            }

            if !span_hits.is_empty() {
                // Keep longest/highest-scoring non-overlapping spans inside this line
                span_hits.sort_by(|a, b| {
                    b.3.partial_cmp(&a.3)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| (b.1 - b.0).cmp(&(a.1 - a.0)))
                });
                let mut accepted_spans: Vec<(usize, usize)> = Vec::new();
                let total_len = cand.lower.len().max(1) as f64;
                let span_w = (cand.max_x - cand.min_x).max(0.0);
                for (start, end, item, score) in span_hits {
                    let overlaps = accepted_spans
                        .iter()
                        .any(|&(s, e)| start < e && end > s);
                    if overlaps {
                        continue;
                    }
                    accepted_spans.push((start, end));
                    let frac = ((start + end) as f64 * 0.5) / total_len;
                    let est_cx = if span_w > 1.0 {
                        cand.min_x + span_w * frac
                    } else {
                        cand.center_x
                    };
                    raw_hits.push(RelicRewardMatch {
                        slug: item.slug.clone(),
                        name: item.name.clone(),
                        ducats: item.ducats,
                        vaulted: item.vaulted,
                        thumb: item.thumb.clone(),
                        is_forma: item.is_forma,
                        center_x: est_cx,
                        score,
                    });
                }
                continue;
            }

            // 2. Fuzzy match for minor OCR character typos (e.g. `Lirnb` -> `Limb`,
            //    `Vadarva` -> `Vadarya`, `Corufeii` -> `Corufell`, `Lavos Prirne Chassis`).
            //    For Prime items, compare base prefix & part suffix independently so shared
            //    `" prime blueprint"` text never lets `Paris` fuzzy-match `Wisp`.
            let cand_prime = split_prime_parts(&cand.lower);
            let has_relic_keyword = cand_prime.is_some()
                || cand.lower.contains("prime")
                || cand.lower.contains("forma")
                || cand.lower.contains("blueprint");
            // Single-word squad usernames (e.g. `palorand375`, `cuteEness`) without any relic
            // keyword must never fuzzy-match multi-word Prime part names.
            if !has_relic_keyword && !cand.lower.contains(' ') {
                continue;
            }
            let mut best: Option<(&CatalogEntry, f64)> = None;
            let min_jw = if has_relic_keyword { 0.84 } else { 0.90 };
            for item in &catalog {
                let mut score = 0.0;
                if let (Some((ref c_pre, ref c_suf)), Some((ref i_pre, ref i_suf))) =
                    (&cand_prime, split_prime_parts(&item.name_lower))
                {
                    if let Some(s) = score_prime_fuzzy_match(
                        &cand.lower,
                        c_pre,
                        c_suf,
                        &item.name_lower,
                        i_pre,
                        i_suf,
                    ) {
                        score = s;
                    }
                } else if cand_prime.is_none() {
                    if cand.lower.len().abs_diff(item.name_lower.len()) <= 6 {
                        let jw = jaro_winkler(&cand.lower, &item.name_lower);
                        if jw >= min_jw {
                            score = jw;
                        }
                    }
                    if let Some(ref no_bp) = item.no_bp_lower {
                        if cand.lower.len().abs_diff(no_bp.len()) <= 5 {
                            let jw = jaro_winkler(&cand.lower, no_bp) * 0.97;
                            if jw >= min_jw && jw > score {
                                score = jw;
                            }
                        }
                    }
                }
                if score > 0.0 && best.map(|(_, s)| score > s).unwrap_or(true) {
                    best = Some((item, score));
                }
            }
            if let Some((item, score)) = best {
                raw_hits.push(RelicRewardMatch {
                    slug: item.slug.clone(),
                    name: item.name.clone(),
                    ducats: item.ducats,
                    vaulted: item.vaulted,
                    thumb: item.thumb.clone(),
                    is_forma: item.is_forma,
                    center_x: cand.center_x,
                    score,
                });
            }
        }

        // Deduplicate overlapping horizontal hits using scale-aware column spacing!
        // On a 56%-wide relic band, adjacent cards are ~16%-24% of `frame_width` apart (~160-240px
        // on 1080p-1440p). Using ~11% of `frame_width` (min 85px) prevents multi-pass / merged-line
        // coordinate jitter from duplicating the same card, while still allowing two players who
        // rolled the same drop in distinct slots (~15%+ apart) to both appear!
        let col_gap = (frame_width * 0.105).clamp(80.0, 185.0);
        let same_slug_gap = (frame_width * 0.125).clamp(95.0, 200.0);

        raw_hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.name.len().cmp(&a.name.len()))
        });
        let mut deduped: Vec<RelicRewardMatch> = Vec::new();
        for hit in raw_hits {
            let overlaps = deduped.iter().any(|existing| {
                let dx = (existing.center_x - hit.center_x).abs();
                if existing.slug == hit.slug {
                    dx < same_slug_gap
                } else {
                    dx < col_gap
                }
            });
            if !overlaps {
                deduped.push(hit);
            }
        }

        // Sort left-to-right to match Warframe's reward screen order
        deduped.sort_by(|a, b| {
            a.center_x
                .partial_cmp(&b.center_x)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        deduped.truncate(4);

        // Fallback/cross-check using the local player's EE.log reward path if OCR missed it
        // Handles internal Lotus quirks like `PrimeDaikyuBlueprint` ("prime daikyu blueprint")
        // and `LavosPrimeHelmetBlueprint` ("lavos prime helmet blueprint" -> neuroptics).
        if let Some(hint) = own_reward_hint {
            let normalized_hint = hint
                .trim()
                .to_lowercase()
                .replace(" helmet ", " neuroptics ")
                .replace(" helmet", " neuroptics");
            let mut hint_words: Vec<&str> = normalized_hint.split_whitespace().collect();
            hint_words.sort_unstable();
            if !normalized_hint.is_empty() && deduped.len() < 4 {
                let already_present = deduped.iter().any(|m| {
                    let ml = m.name.to_lowercase();
                    let mut mw: Vec<&str> = ml.split_whitespace().collect();
                    mw.sort_unstable();
                    ml == normalized_hint
                        || mw == hint_words
                        || jaro_winkler(&ml, &normalized_hint) >= 0.90
                });
                if !already_present {
                    // Only accept exact / exact-word-set matches for EE.log hints â€” never fuzzy
                    // Jaro-Winkler, because internal Lotus codenames (e.g. `PrimePolearmHandle`
                    // for Orthos Prime Handle) must not hallucinate an unrelated 4th reward card.
                    let exact = catalog.iter().find(|c| {
                        let mut cw: Vec<&str> = c.name_lower.split_whitespace().collect();
                        cw.sort_unstable();
                        c.name_lower == normalized_hint
                            || cw == hint_words
                            || c.no_bp_lower.as_deref() == Some(normalized_hint.as_str())
                            || format!("{normalized_hint} blueprint") == c.name_lower
                    });
                    if let Some(entry) = exact {
                        deduped.insert(
                            0,
                            RelicRewardMatch {
                                slug: entry.slug.clone(),
                                name: entry.name.clone(),
                                ducats: entry.ducats,
                                vaulted: entry.vaulted,
                                thumb: entry.thumb.clone(),
                                is_forma: entry.is_forma,
                                center_x: 0.0,
                                score: 1.0,
                            },
                        );
                    }
                }
            }
        }

        Ok(deduped)
    }

}
