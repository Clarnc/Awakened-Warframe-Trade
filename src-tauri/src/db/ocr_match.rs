use std::collections::{HashMap, HashSet};
use rusqlite::params;
use strsim::jaro_winkler;

use crate::market::CachedItem;
use crate::ocr::{match_untradable_card, ParsedModCard};
use crate::platform::OcrLine;

use super::cache::{clean_ocr_text, compat_matches, contains_word_boundary, normalize_stat_fingerprint, ItemCache};
use super::models::{CacheError, OcrMatchOutcome};
use super::tooltip_extract::{extract_cropped_tooltip_top_title, extract_inventory_tooltip_title, strip_tooltip_header_badges};

impl ItemCache {
    /// and category pill (`compat_name`). Works even when Warframe's cursor obscures the title!
    fn match_card_against_wfcd_mods(
        &self,
        card: &ParsedModCard,
    ) -> Result<Option<(String, bool, f64)>, CacheError> {
        let title_lower = clean_ocr_text(&card.title_lines.join(" ")).to_lowercase();
        let body_raw = {
            let mut parts: Vec<String> = card.stats.iter().map(|s| s.raw_label.clone()).collect();
            parts.extend(card.description_lines.iter().cloned());
            parts.join(" ")
        };
        let card_fp = normalize_stat_fingerprint(&body_raw);
        let card_fp_words: HashSet<&str> = card_fp.split_whitespace().collect();
        let card_cat = card.category.as_deref().unwrap_or("");

        if title_lower.is_empty() && card_fp_words.len() < 2 {
            return Ok(None);
        }

        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT name, name_lower, compat_name, tradable, stat_fingerprint
             FROM warframe_mods",
        )?;

        let title_words: HashSet<&str> = title_lower
            .split_whitespace()
            .filter(|w| w.len() >= 3)
            .collect();

        let mut best: Option<(f64, String, bool)> = None;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i32>(3)? != 0,
                row.get::<_, String>(4)?,
            ))
        })?;

        for row in rows.filter_map(Result::ok) {
            let (mod_name, mod_lower, mod_compat, tradable, mod_fp) = row;

            // 1. Title similarity score (0.0..1.0)
            let title_score = if title_lower.is_empty() {
                0.0
            } else if title_lower == mod_lower {
                1.0
            } else if title_lower.len() >= 5 && contains_word_boundary(&title_lower, &mod_lower) {
                0.92
            } else {
                let jw = jaro_winkler(&title_lower, &mod_lower);
                if jw >= 0.82 {
                    jw * 0.92
                } else if !title_words.is_empty() {
                    let mod_words: HashSet<&str> = mod_lower
                        .split_whitespace()
                        .filter(|w| w.len() >= 3)
                        .collect();
                    let shared = title_words.intersection(&mod_words).count();
                    if shared > 0 && !mod_words.is_empty() {
                        (shared as f64 / mod_words.len().max(title_words.len()) as f64) * 0.72
                    } else {
                        0.0
                    }
                } else {
                    0.0
                }
            };

            // 2. Stat-fingerprint F1 overlap score (rank-independent, cursor-proof!)
            let stat_f1 = if !card_fp_words.is_empty() && !mod_fp.is_empty() {
                let mod_fp_words: HashSet<&str> = mod_fp.split_whitespace().collect();
                if mod_fp_words.is_empty() {
                    0.0
                } else {
                    let overlap = card_fp_words.intersection(&mod_fp_words).count();
                    if overlap == 0 {
                        0.0
                    } else {
                        let prec = overlap as f64 / card_fp_words.len() as f64;
                        let rec = overlap as f64 / mod_fp_words.len() as f64;
                        (2.0 * prec * rec) / (prec + rec)
                    }
                }
            } else {
                0.0
            };

            // Skip completely unrelated rows quickly
            if title_score < 0.30 && stat_f1 < 0.45 {
                continue;
            }

            // 3. Category (`compat_name`) alignment
            let cat_cmp = compat_matches(card_cat, mod_compat.as_deref().unwrap_or(""));
            let cat_adj = match cat_cmp {
                1 => 0.16,
                -1 => -0.18,
                _ => 0.0,
            };

            // 3b. Variant prefix parity (`Primed`, `Galvanized`, `Umbral`, `Archon`, `Amalgam`,
            //     `Sacrificial`, `Flawed`, `Necramech`, `Peculiar`, etc.): if the card title clearly
            //     says `Necramech Streamline` or `Primed Firestorm`, NEVER let the base mod beat it!
            const VARIANT_PREFIXES: &[&str] = &[
                "primed",
                "galvanized",
                "umbral",
                "archon",
                "amalgam",
                "sacrificial",
                "flawed",
                "necramech",
                "peculiar",
                "archwing",
                "railjack",
                "parazon",
            ];
            let title_variant = VARIANT_PREFIXES
                .iter()
                .copied()
                .find(|p| contains_word_boundary(&title_lower, p));
            let mod_variant = VARIANT_PREFIXES
                .iter()
                .copied()
                .find(|p| contains_word_boundary(&mod_lower, p));
            let variant_penalty = match (title_variant, mod_variant) {
                (Some(tv), Some(mv)) if tv == mv => 0.0,
                (Some(_), _) => 0.45,
                (None, Some(_)) if title_lower.len() >= 5 => 0.35,
                _ => 0.0,
            };

            // Combine title + stat fingerprint:
            // Penalize single-stat normal mods when the scanned card clearly has extra stats
            // not present in the candidate mod (prevents Amalgam mods from matching base variants).
            let missing_stat_penalty = if card.stats.len() >= 2 && stat_f1 > 0.0 && stat_f1 < 0.55 {
                0.28
            } else {
                0.0
            };

            let combined = if card_fp_words.len() >= 2 {
                title_score * 0.52 + stat_f1 * 0.62 + cat_adj - missing_stat_penalty - variant_penalty
            } else {
                title_score * 0.90 + stat_f1 * 0.20 + cat_adj - variant_penalty
            };

            let threshold = if title_score >= 0.90 {
                0.72
            } else if stat_f1 >= 0.78 && cat_cmp >= 0 {
                // High-confidence stat fingerprint match even when cursor covered the title!
                0.60
            } else {
                0.78
            };

            if combined >= threshold {
                let beats_best = match best.as_ref() {
                    None => true,
                    Some((s, _, prev_tradable)) => {
                        combined > *s + 1e-6
                            || ((combined - *s).abs() <= 1e-6 && tradable && !*prev_tradable)
                    }
                };
                if beats_best {
                    best = Some((combined, mod_name, tradable));
                }
            }
        }

        Ok(best.map(|(score, name, tradable)| (name, tradable, score)))
    }

    /// Strictly matches OCR lines from the hovered card's isolated column against:
    /// 1. Riven card detection
    /// 2. Full WFCD Warframe mod database (stat fingerprinting + automatic tradability)
    /// 3. Canonical untradable fallback catalog
    /// 4. Local SQLite Warframe.market item catalog
    pub fn match_ocr_lines(
        &self,
        lines: &[OcrLine],
        parsed_card: Option<&ParsedModCard>,
        limit: usize,
    ) -> Result<OcrMatchOutcome, CacheError> {
        self.match_ocr_lines_ex(lines, parsed_card, false, limit)
    }

    pub fn match_ocr_lines_ex(
        &self,
        lines: &[OcrLine],
        parsed_card: Option<&ParsedModCard>,
        is_tooltip_crop: bool,
        limit: usize,
    ) -> Result<OcrMatchOutcome, CacheError> {
        if let Some(card) = parsed_card {
            if card.is_riven {
                return Ok(OcrMatchOutcome {
                    untradable_name: None,
                    untradable_reason: None,
                    matches: Vec::new(),
                });
            }

            // First check our canonical untradable catalog (Amalgam / Umbral / Sacrificial / Login Primed)
            if let Some((canonical_name, reason)) = match_untradable_card(card) {
                return Ok(OcrMatchOutcome {
                    untradable_name: Some(canonical_name.to_string()),
                    untradable_reason: Some(reason.to_string()),
                    matches: Vec::new(),
                });
            }

            // Next match against the full WFCD Warframe mod database (title + stat fingerprint + category!)
            if let Ok(Some((wfcd_name, is_tradable, score))) =
                self.match_card_against_wfcd_mods(card)
            {
                // Always trust the synced Warframe.market catalog as the ground truth for tradability:
                // WFCD's Mods.json marks several tradable mods (e.g. Peculiar mods, Parazon/Requiem
                // Lich mods, Antivirus mods) as `tradable: false` even though they are listed on WFM.
                if let Ok(Some(mut market_item)) =
                    self.get_item_by_name_lower(&wfcd_name.to_lowercase())
                {
                    market_item.score = score.max(1.0);
                    return Ok(OcrMatchOutcome {
                        untradable_name: None,
                        untradable_reason: None,
                        matches: vec![market_item],
                    });
                }

                if !is_tradable {
                    return Ok(OcrMatchOutcome {
                        untradable_name: Some(wfcd_name),
                        untradable_reason: Some(
                            "This mod is untradable in Warframe (verified via WFCD mod database)"
                                .to_string(),
                        ),
                        matches: Vec::new(),
                    });
                }
            }
        }

        struct Cand {
            lower: String,
            distance_px: f64,
            from_card_title: bool,
        }

        // Dedicated Warframe Inventory / Prime Parts / Foundry tooltip header extractor:
        // When hovering an inventory tile, Warframe opens a dark bordered popup tooltip whose
        // topmost 1-2 lines are the item's ALL-CAPS title directly above the credit value /
        // description / `Can be exchanged for X Ducats` / `PREVIEW` body (and ABOVE any crafting
        // ingredients like `Akarius Prime Barrel` that would otherwise pollute matching!).
        let looks_like_mod_card = parsed_card
            .map(|c| c.is_riven || !c.stats.is_empty() || c.category.is_some())
            .unwrap_or(false);
        let tooltip_header = if !looks_like_mod_card {
            extract_inventory_tooltip_title(lines).or_else(|| {
                if is_tooltip_crop {
                    extract_cropped_tooltip_top_title(lines)
                } else {
                    None
                }
            })
        } else {
            None
        };

        let mut candidates: Vec<Cand> = Vec::new();
        let mut locked_tooltip = false;

        if let Some(ref hdr_lines) = tooltip_header {
            let joined = strip_tooltip_header_badges(&hdr_lines.join(" ")).to_lowercase();
            if joined.len() >= 3 {
                candidates.push(Cand {
                    lower: joined,
                    distance_px: 0.0,
                    from_card_title: true,
                });
                locked_tooltip = true;
            }
            if hdr_lines.len() > 1 {
                for hl in hdr_lines {
                    let c = strip_tooltip_header_badges(hl).to_lowercase();
                    if c.len() >= 5 {
                        candidates.push(Cand {
                            lower: c,
                            distance_px: 35.0,
                            from_card_title: false,
                        });
                    }
                }
            }
        }

        // If we locked onto a hovered mod card's column, build candidates STRICTLY from that card!
        let card_cx = parsed_card.and_then(|c| c.card_center_x);
        if !locked_tooltip {
            if let Some(card) = parsed_card {
                if !card.title_lines.is_empty() {
                    let joined = clean_ocr_text(&card.title_lines.join(" ")).to_lowercase();
                    if joined.len() >= 3 {
                        candidates.push(Cand {
                            lower: joined,
                            distance_px: 0.0,
                            from_card_title: true,
                        });
                    }
                    for tl in &card.title_lines {
                        let c = clean_ocr_text(tl).to_lowercase();
                        if c.len() >= 3 {
                            candidates.push(Cand {
                                lower: c,
                                distance_px: 8.0,
                                from_card_title: true,
                            });
                        }
                    }
                }
            }

            // Gather OCR lines strictly inside the hovered card's X-column (if anchored) or near cursor
            let mut nearby: Vec<(&OcrLine, String)> = lines
                .iter()
                .filter(|l| match card_cx {
                    Some(cx) => (l.center_x - cx).abs() <= 105.0,
                    None => l.distance_px <= 165.0,
                })
                .filter_map(|l| {
                    let cleaned = clean_ocr_text(&l.text);
                    if cleaned.len() >= 3 {
                        Some((l, cleaned))
                    } else {
                        None
                    }
                })
                .collect();

            if nearby.is_empty() && card_cx.is_none() {
                nearby = lines
                    .iter()
                    .filter_map(|l| {
                        let cleaned = clean_ocr_text(&l.text);
                        if cleaned.len() >= 3 {
                            Some((l, cleaned))
                        } else {
                            None
                        }
                    })
                    .collect();
            }

            nearby.sort_by(|a, b| {
                a.0.center_y
                    .partial_cmp(&b.0.center_y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            for (line, display) in &nearby {
                candidates.push(Cand {
                    lower: display.to_lowercase(),
                    distance_px: line.distance_px,
                    from_card_title: false,
                });
            }

            // Column-aware 2-line and 3-line vertical merging (handles wrapped inventory tiles
            // like `Equinox Prime` / `Neuroptics` / `Blueprint` even when neighboring tiles share Y!)
            for i in 0..nearby.len() {
                let (l1, d1) = &nearby[i];
                for j in (i + 1)..nearby.len() {
                    let (l2, d2) = &nearby[j];
                    let dy12 = l2.center_y - l1.center_y;
                    if dy12 > 44.0 {
                        break;
                    }
                    if dy12 >= 2.0 && (l2.center_x - l1.center_x).abs() <= 75.0 {
                        let joined2 = format!("{d1} {d2}");
                        candidates.push(Cand {
                            lower: joined2.to_lowercase(),
                            distance_px: l1.distance_px.min(l2.distance_px),
                            from_card_title: false,
                        });
                        // Try 3rd stacked line in the same column
                        for (l3, d3) in nearby.iter().skip(j + 1) {
                            let dy23 = l3.center_y - l2.center_y;
                            if dy23 > 44.0 {
                                break;
                            }
                            if dy23 >= 2.0 && (l3.center_x - l2.center_x).abs() <= 75.0 {
                                let joined3 = format!("{d1} {d2} {d3}");
                                candidates.push(Cand {
                                    lower: joined3.to_lowercase(),
                                    distance_px: l1
                                        .distance_px
                                        .min(l2.distance_px)
                                        .min(l3.distance_px),
                                    from_card_title: false,
                                });
                            }
                        }
                    }
                }
            }
        }

        if candidates.is_empty() {
            return Ok(OcrMatchOutcome {
                untradable_name: None,
                untradable_reason: None,
                matches: Vec::new(),
            });
        }

        // Strictly match tradable items in the local SQLite catalog
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, name_lower, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
             FROM items",
        )?;

        let mut best_by_id: HashMap<String, CachedItem> = HashMap::new();
        let rows = stmt.query_map([], |row| {
            let tags_json: String = row.get(4)?;
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            let vaulted_int: Option<i32> = row.get(7)?;
            Ok((
                CachedItem {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    tags,
                    ducats: row.get(5)?,
                    max_rank: row.get(6)?,
                    vaulted: vaulted_int.map(|v| v != 0),
                    trading_tax: row.get(8)?,
                    thumb: row.get(9)?,
                    score: 0.0,
                },
                row.get::<_, String>(3)?,
            ))
        })?;

        for row in rows.filter_map(Result::ok) {
            let (mut item, name_lower) = row;
            let mut best_score = 0.0_f64;

            for cand in &candidates {
                let text_score = if cand.lower == name_lower {
                    1.0
                } else if name_lower.len() >= 7
                    && contains_word_boundary(&cand.lower, &name_lower)
                {
                    0.94
                } else {
                    // Never allow fuzzy matching to turn `"Aklex Prime"` / `"Corvas Prime"` into
                    // `"Aklex Prime Set"` / `"Corvas Prime Set"` when OCR text lacks `"set"`, and
                    // for multi-word items require matching word count + first-word similarity so
                    // `"Boar Prime Blueprint"` never fuzzy-matches `"Braton/Khora/Gara Prime Blueprint"`.
                    let fuzzy_set_forbidden = name_lower.ends_with(" set")
                        && !contains_word_boundary(&cand.lower, "set");
                    let len_diff = cand.lower.len().abs_diff(name_lower.len());
                    let allow_fuzzy = !looks_like_mod_card
                        || cand.from_card_title
                        || name_lower.contains(' ');
                    if allow_fuzzy && !fuzzy_set_forbidden && len_diff <= 4 && name_lower.len() >= 5 {
                        let cand_words: Vec<&str> = cand.lower.split_whitespace().collect();
                        let name_words: Vec<&str> = name_lower.split_whitespace().collect();
                        let word_gate = if name_words.len() >= 2 {
                            cand_words.len() == name_words.len()
                                && jaro_winkler(cand_words[0], name_words[0]) >= 0.84
                        } else {
                            cand_words.len() == 1
                        };
                        if word_gate {
                            let jw = jaro_winkler(&cand.lower, &name_lower);
                            if jw >= 0.90 {
                                jw
                            } else {
                                0.0
                            }
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    }
                };

                if text_score > 0.0 {
                    // Enforce variant prefix parity (e.g. `Necramech Streamline` must never lose to `Streamline`)
                    const FALLBACK_PREFIXES: &[&str] = &[
                        "primed",
                        "galvanized",
                        "umbral",
                        "archon",
                        "amalgam",
                        "sacrificial",
                        "flawed",
                        "necramech",
                        "peculiar",
                    ];
                    let cand_prefix = FALLBACK_PREFIXES
                        .iter()
                        .copied()
                        .find(|p| contains_word_boundary(&cand.lower, p));
                    let item_prefix = FALLBACK_PREFIXES
                        .iter()
                        .copied()
                        .find(|p| contains_word_boundary(&name_lower, p));
                    let prefix_penalty = match (cand_prefix, item_prefix) {
                        (Some(cp), Some(ip)) if cp == ip => 0.0,
                        (Some(_), _) => 0.40,
                        (None, Some(_)) => 0.25,
                        _ => 0.0,
                    };
                    let bonus = if cand.from_card_title { 0.14 } else { 0.0 };
                    let proximity_penalty = if cand.from_card_title {
                        0.0
                    } else {
                        (cand.distance_px / 500.0).min(0.30)
                    };
                    let combined = text_score + bonus - proximity_penalty - prefix_penalty;
                    if combined > best_score {
                        best_score = combined;
                    }
                }
            }

            if best_score >= 0.78 {
                item.score = best_score;
                let replace = best_by_id
                    .get(&item.id)
                    .map(|prev| best_score > prev.score)
                    .unwrap_or(true);
                if replace {
                    best_by_id.insert(item.id.clone(), item);
                }
            }
        }

        let mut matched: Vec<CachedItem> = best_by_id.into_values().collect();
        matched.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.name.len().cmp(&a.name.len()))
        });
        matched.truncate(limit);

        Ok(OcrMatchOutcome {
            untradable_name: None,
            untradable_reason: None,
            matches: matched,
        })
    }

    /// Finds all sibling components + Set belonging to the same multi-component Warframe/weapon/
    /// sentinel/archwing family (e.g. `Equinox Prime Neuroptics Blueprint` -> `Equinox Prime Set`,
    /// `Equinox Prime Blueprint`, `Equinox Prime Chassis Blueprint`, `Equinox Prime Neuroptics Blueprint`,
    /// `Equinox Prime Systems Blueprint`). Returns an empty Vec if the item is not part of a multi-part set.
    pub fn find_related_component_items(
        &self,
        item_name: &str,
    ) -> Result<Vec<CachedItem>, CacheError> {
        const COMPONENT_SUFFIXES: &[&str] = &[
            " set",
            " neuroptics blueprint",
            " chassis blueprint",
            " systems blueprint",
            " harness blueprint",
            " wings blueprint",
            " cerebrum blueprint",
            " carapace blueprint",
            " casing blueprint",
            " engine blueprint",
            " weapon pod blueprint",
            " pod blueprint",
            " fuselage blueprint",
            " avionics blueprint",
            " collar blueprint",
            " main blueprint",
            " blueprint",
            " upper limb",
            " lower limb",
            " weapon pod",
            " neuroptics",
            " chassis",
            " systems",
            " harness",
            " wings",
            " cerebrum",
            " carapace",
            " casing",
            " engine",
            " fuselage",
            " avionics",
            " pod",
            " barrel",
            " receiver",
            " stock",
            " link",
            " blades",
            " blade",
            " handle",
            " hilt",
            " guard",
            " grip",
            " string",
            " limb",
            " pouch",
            " stars",
            " head",
            " ornament",
            " gauntlet",
            " disc",
            " boot",
            " chain",
            " buckle",
            " band",
            " motor",
            " core",
            " subcortex",
            " rivet",
            " emitter",
        ];

        let lower = item_name.trim().to_lowercase();
        let Some(base) = COMPONENT_SUFFIXES
            .iter()
            .find_map(|sfx| lower.strip_suffix(sfx))
            .map(str::trim)
            .filter(|b| b.len() >= 3 && *b != "prime" && *b != "forma")
        else {
            return Ok(Vec::new());
        };

        let prefix_with_space = format!("{base} ");
        let like_pattern = format!("{base} %");

        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, name_lower, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
             FROM items
             WHERE name_lower LIKE ?1",
        )?;

        let rows = stmt.query_map(params![like_pattern], |row| {
            let tags_json: String = row.get(4)?;
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            let vaulted_int: Option<i32> = row.get(7)?;
            Ok((
                CachedItem {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    tags,
                    ducats: row.get(5)?,
                    max_rank: row.get(6)?,
                    vaulted: vaulted_int.map(|v| v != 0),
                    trading_tax: row.get(8)?,
                    thumb: row.get(9)?,
                    score: 1.0,
                },
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut family: Vec<(CachedItem, String)> = Vec::new();
        for (item, cand_lower) in rows.flatten() {
            let Some(rest) = cand_lower.strip_prefix(&prefix_with_space) else {
                continue;
            };
            let rest_with_space = format!(" {rest}");
            if COMPONENT_SUFFIXES.contains(&rest_with_space.as_str()) {
                family.push((item, rest.to_string()));
            }
        }

        if family.len() <= 1 {
            return Ok(Vec::new());
        }

        // Order: Set -> Main Blueprint -> remaining components alphabetically
        family.sort_by(|(_, a_rest), (_, b_rest)| {
            let rank = |r: &str| match r {
                "set" => 0u8,
                "blueprint" | "main blueprint" => 1u8,
                _ => 2u8,
            };
            rank(a_rest)
                .cmp(&rank(b_rest))
                .then_with(|| a_rest.cmp(b_rest))
        });

        Ok(family.into_iter().map(|(item, _)| item).collect())
    }

    pub fn find_related_component_items_by_slug(
        &self,
        slug: &str,
    ) -> Result<Vec<CachedItem>, CacheError> {
        let name: Option<String> = {
            let conn = self.conn.lock().expect("SQLite mutex poisoned");
            conn.query_row(
                "SELECT name FROM items WHERE slug = ?1 LIMIT 1",
                params![slug],
                |row| row.get(0),
            )
            .ok()
        };
        match name {
            Some(n) => self.find_related_component_items(&n),
            None => Ok(Vec::new()),
        }
    }
}


