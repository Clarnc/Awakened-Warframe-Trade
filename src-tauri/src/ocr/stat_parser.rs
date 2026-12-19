use strsim::jaro_winkler;

use crate::market::CachedRivenAttribute;

use super::mod_parser::{clean_warframe_text, ParsedStat};

pub(super) fn sanitize_trait_label(raw: &str) -> String {
    // Strip (...) notes like "(x2 for Heavy Attacks)" or unclosed "(x2 for Heavy"
    let mut no_paren = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => no_paren.push(ch),
            _ => {}
        }
    }

    let trimmed = no_paren.trim();
    let lower = trimmed.to_lowercase();
    if lower == "ypuncture" {
        return "Puncture".to_string();
    }

    // Strip isolated 1-3 char icon glyph token before a known label (e.g. "Z Toxin", "Y Puncture",
    // "* Viral", "4 Electricity", "( Slash", "# Corrosive") or glued symbol prefix ("*Viral", "/Slash").
    const STAT_KEYWORDS: &[&str] = &[
        "puncture",
        "impact",
        "slash",
        "toxin",
        "heat",
        "cold",
        "electric",
        "electricity",
        "viral",
        "corrosive",
        "radiation",
        "magnetic",
        "gas",
        "blast",
        "weak point",
        "weakpoint",
        "critical",
        "status",
        "damage",
        "multishot",
        "fire rate",
        "attack speed",
        "reload",
        "magazine",
        "ammo",
        "punch",
        "zoom",
        "recoil",
        "range",
        "combo",
        "finisher",
        "projectile",
    ];

    // First strip leading non-alphabetic icon noise glued onto a keyword (e.g. "*Viral" -> "Viral")
    let stripped_sym = trimmed.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
    if stripped_sym.len() < trimmed.len() {
        let sl = stripped_sym.to_lowercase();
        if STAT_KEYWORDS.iter().any(|kw| sl.starts_with(kw)) {
            return stripped_sym.to_string();
        }
    }

    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() >= 2 && parts[0].chars().count() <= 3 {
        let rest = parts[1..].join(" ");
        let rest_l = rest.to_lowercase();
        if STAT_KEYWORDS.iter().any(|kw| rest_l.starts_with(kw)) {
            return rest;
        }
    }

    trimmed.to_string()
}

/// Repairs Windows OCR fusing the `%` glyph onto a 1-decimal percentage as trailing `70` or `96`
/// (e.g. `"+145.270 Critical Chance"` -> `(145.2, Some("%"))`). Ported from RivenLens `parser.py`!
fn repair_fused_percent(num_str: &str, unit: Option<String>) -> (f64, Option<String>) {
    if unit.is_none() {
        if let Some((whole, frac)) = num_str.split_once('.') {
            if frac.len() == 3 && (frac.ends_with("70") || frac.ends_with("96")) {
                let repaired = format!("{whole}.{}", &frac[..1]);
                if let Ok(v) = repaired.parse::<f64>() {
                    return (v, Some("%".to_string()));
                }
            }
        }
    }
    (num_str.parse::<f64>().unwrap_or(0.0), unit)
}

/// Helper: checks whether a label looks like a Warframe faction damage trait
/// (even when OCR clips or garbles the tail, e.g. `"Damage to Infest"`, `"Damage to Infec"`, `"Damage vs Grinee"`).
fn is_faction_damage_label(label_lower: &str) -> bool {
    let has_dmg = label_lower.contains("damage") || label_lower.contains("dmg");
    let has_faction = label_lower.contains("infest")
        || label_lower.contains("infec")
        || label_lower.contains("infe")
        || label_lower.contains("grineer")
        || label_lower.contains("grinee")
        || label_lower.contains("grine")
        || label_lower.contains("corpus")
        || label_lower.contains("corpu")
        || label_lower.contains("orokin")
        || label_lower.contains("corrupted")
        || label_lower.contains("sentient");
    has_dmg && has_faction
}

/// Scans a numeric prefix from OCR text (e.g. `137.2`, `l37.2`, `1O3.8`), normalizing common
/// condensed-font OCR digit confusions (`O`/`o` -> `0`, `l`/`I`/`|` -> `1`) ONLY when the token
/// contains at least one true ASCII digit so alphabetic words are never mistaken for numbers.
fn scan_ocr_number(rest: &str) -> (usize, String, bool) {
    let mut num_end = 0usize;
    let mut seen_dot = false;
    let mut digit_count = 0usize;
    let mut norm = String::with_capacity(8);

    let chars: Vec<(usize, char)> = rest.char_indices().collect();
    for (i, &(byte_idx, ch)) in chars.iter().enumerate() {
        if ch.is_ascii_digit() {
            digit_count += 1;
            num_end = byte_idx + ch.len_utf8();
            norm.push(ch);
        } else if (ch == '.' || ch == ',') && !seen_dot {
            let next_is_num = chars
                .get(i + 1)
                .map(|(_, nc)| nc.is_ascii_digit() || matches!(nc, 'O' | 'o' | 'l' | 'I' | '|'))
                .unwrap_or(false);
            if next_is_num && (digit_count > 0 || !norm.is_empty()) {
                seen_dot = true;
                num_end = byte_idx + ch.len_utf8();
                norm.push('.');
            } else {
                break;
            }
        } else if matches!(ch, 'O' | 'o' | 'l' | 'I' | '|') {
            // Only accept a lookalike letter when adjacent to a real digit or decimal point
            let next_is_digit_or_dot = chars
                .get(i + 1)
                .map(|(_, nc)| nc.is_ascii_digit() || matches!(nc, '.' | ',' | '%'))
                .unwrap_or(false);
            if digit_count > 0 || next_is_digit_or_dot {
                num_end = byte_idx + ch.len_utf8();
                norm.push(if matches!(ch, 'O' | 'o') { '0' } else { '1' });
            } else {
                break;
            }
        } else {
            break;
        }
    }

    if digit_count == 0 {
        return (0, String::new(), false);
    }
    (num_end, norm, seen_dot)
}

/// Strips leading 1–3 char icon noise (such as Riven Splicing `LOCK TRAIT` padlock glyphs
/// read by OCR as `6 `, `8 `, `0 `, `O `, `G `, `& `, etc.) immediately preceding an explicit
/// `+NN`, `-NN`, or `xN.NN` stat token (e.g. `"6 +53,5% Ammo"` -> `"+53,5% Ammo"`).
fn strip_leading_stat_icon_noise(trimmed: &str) -> &str {
    let Some(first) = trimmed.chars().next() else {
        return trimmed;
    };
    if matches!(first, '+' | '-') {
        return trimmed;
    }
    for (byte_idx, ch) in trimmed.char_indices().skip(1) {
        if ch == '(' {
            break;
        }
        let prefix = trimmed[..byte_idx].trim();
        if prefix.chars().count() > 3 {
            break;
        }
        let tail = &trimmed[byte_idx..];
        if matches!(ch, '+' | '-') {
            let after_sign = tail[ch.len_utf8()..].trim_start();
            if after_sign
                .chars()
                .next()
                .map(|c| c.is_ascii_digit() || matches!(c, 'O' | 'o' | 'l' | 'I' | '|'))
                .unwrap_or(false)
            {
                return tail;
            }
        } else if matches!(ch, 'x' | 'X') && prefix.chars().all(|c| !c.is_ascii_alphabetic()) {
            let after_x = tail[ch.len_utf8()..].trim_start();
            let mut cs = after_x.chars();
            if let (Some(d), Some(sep)) = (cs.next(), cs.next()) {
                if matches!(d, '0' | '1' | '2') && matches!(sep, '.' | ',') {
                    return tail;
                }
            }
        }
    }
    trimmed
}

/// Checks whether `combined` is a genuine multi-word Riven attribute extension (where every word
/// of the combined label belongs to the matched attribute, preventing unrelated single-word stats
/// like `"Toxin"` from swallowing subsequent lines via loose substring matching).
pub(super) fn is_cohesive_riven_attr_extension(
    combined: &str,
    riven_attrs: &[CachedRivenAttribute],
) -> bool {
    let Some((slug, name)) = match_riven_attribute(combined, riven_attrs) else {
        return false;
    };
    let cleaned = normalize_attr_words(&sanitize_trait_label(combined));
    if cleaned.is_empty() {
        return false;
    }
    let aliased = TRAIT_ALIASES
        .iter()
        .find(|(alias, _)| *alias == cleaned)
        .map(|(_, canon)| (*canon).to_string())
        .unwrap_or(cleaned);
    let hay = format!(
        " {} {} ",
        normalize_attr_words(&name),
        normalize_attr_words(&slug)
    );
    aliased
        .split_whitespace()
        .filter(|w| !matches!(*w, "to" | "vs" | "on" | "for" | "of"))
        .all(|w| hay.contains(&format!(" {w} ")))
}

/// Parses the start of a stat line (`+85% Critical Damage`, `-24.3% Zoom`, `x1.35 Damage to Grineer`,
/// `6 +53,5% Ammo`, `x0.63 Damage to Infest`, `0.63x Damage to Infested`,
/// `+145.270 Critical Chance`, `t93.2% Fire Rate`, or wrapped `+145.2% Critical`).
pub fn parse_stat_start(line: &str) -> Option<ParsedStat> {
    let cleaned = clean_warframe_text(line);
    let trimmed = strip_leading_stat_icon_noise(cleaned.trim());
    let first = trimmed.chars().next()?;

    // Faction damage multiplier (`x1.45 Damage to Grineer`, `x0.63 Damage to Infest`,
    // `0.63x Damage to Infested`, or bare `0.63 Damage to Infested` if OCR dropped `x`),
    // plus recovery for percentage stats where `+` was clipped or misread as `t`/`~`/`•`.
    let is_stray_plus_glyph = matches!(first, 't' | 'T' | '~' | '•' | '·' | '^');
    if matches!(first, 'x' | 'X' | '*') || first.is_ascii_digit() || is_stray_plus_glyph {
        let had_prefix_x = matches!(first, 'x' | 'X' | '*');
        let rest = if had_prefix_x || is_stray_plus_glyph {
            trimmed[first.len_utf8()..].trim_start()
        } else {
            trimmed
        };
        let (num_end, num_norm, seen_dot) = scan_ocr_number(rest);
        if num_end > 0 {
            let after_num = rest[num_end..].trim_start();
            let (had_suffix_x, label_raw) = if let Some(s) = after_num.strip_prefix('x') {
                (true, s.trim())
            } else if let Some(s) = after_num.strip_prefix('X') {
                (true, s.trim())
            } else {
                (false, after_num)
            };

            if let Ok(mult) = num_norm.parse::<f64>() {
                // Recovery for percentage stat lines where OCR clipped or misread the leading `+` / `-`
                // (e.g. `93.2% Fire Rate`, `118.4% Slash`, `102.% Corosiv`, or `t93.2% Fire Rate`).
                if !had_prefix_x && !had_suffix_x {
                    let after_pct = after_num
                        .strip_prefix('%')
                        .or_else(|| after_num.strip_prefix(".%"))
                        .or_else(|| after_num.strip_prefix(",%"));
                    if let Some(after_pct) = after_pct {
                        let pct_label = sanitize_trait_label(after_pct.trim());
                        let alpha_count =
                            pct_label.chars().filter(|c| c.is_alphabetic()).count();
                        let val = if !seen_dot && (500.0..=9999.0).contains(&mult) {
                            mult / 10.0
                        } else {
                            mult
                        };
                        if val > 0.0 && val <= 999.0 && alpha_count >= 3 {
                            return Some(ParsedStat {
                                value: val,
                                positive: true,
                                sign_explicit: false,
                                unit: Some("%".into()),
                                raw_label: pct_label,
                                riven_attr_slug: None,
                                riven_attr_name: None,
                            });
                        }
                    }

                    // Recovery when OCR clipped BOTH the leading `+`/`-` AND `%` on a decimal stat
                    // (e.g. `108.1 Critical Damage`). Requires a decimal point AND an exact/canonical Riven stat!
                    if !is_stray_plus_glyph && seen_dot && mult >= 5.0 && mult <= 999.0 {
                        let bare_label = sanitize_trait_label(after_num.trim());
                        let alpha_count =
                            bare_label.chars().filter(|c| c.is_alphabetic()).count();
                        if alpha_count >= 5 && match_riven_attribute(&bare_label, &[]).is_some() {
                            return Some(ParsedStat {
                                value: mult,
                                positive: true,
                                sign_explicit: false,
                                unit: Some("%".into()),
                                raw_label: bare_label,
                                riven_attr_slug: None,
                                riven_attr_name: None,
                            });
                        }
                    }
                }

                if is_stray_plus_glyph {
                    return None;
                }

                let label = sanitize_trait_label(label_raw);
                let label_lower = label.to_lowercase();
                let is_plausible_mult = (0.15..=2.5).contains(&mult);
                let accept = if had_prefix_x || had_suffix_x {
                    is_plausible_mult
                        && (label.is_empty()
                            || label_lower.contains("damage")
                            || label_lower.contains("dmg")
                            || label_lower.contains("infest")
                            || label_lower.contains("grineer")
                            || label_lower.contains("corpus"))
                } else {
                    // Bare decimal without `x` MUST explicitly mention faction damage so we
                    // never misread a capacity/MR/roll number as a faction stat!
                    seen_dot && is_plausible_mult && is_faction_damage_label(&label_lower)
                };

                if accept {
                    return Some(ParsedStat {
                        value: mult,
                        positive: mult >= 1.0,
                        sign_explicit: true,
                        unit: Some("x".into()),
                        raw_label: label,
                        riven_attr_slug: None,
                        riven_attr_name: None,
                    });
                }
            }
        }
        return None;
    }

    if first != '+' && first != '-' {
        return None;
    }
    let sign_positive = first == '+';
    let rest = trimmed[1..].trim_start();

    let (num_end, num_norm, seen_dot) = scan_ocr_number(rest);
    if num_end == 0 {
        return None;
    }

    let after_num = rest[num_end..].trim_start();

    let (raw_unit, label_part) = if let Some(s) = after_num
        .strip_prefix('%')
        .or_else(|| after_num.strip_prefix(".%"))
        .or_else(|| after_num.strip_prefix(",%"))
    {
        (Some("%".to_string()), s.trim())
    } else if let Some(s) = after_num.strip_prefix("s ") {
        (Some("s".to_string()), s.trim())
    } else if let Some(s) = after_num.strip_prefix("m ") {
        (Some("m".to_string()), s.trim())
    } else if let Some(s) = after_num.strip_prefix('x') {
        (Some("x".to_string()), s.trim())
    } else {
        (None, after_num.trim())
    };

    let (mut abs_val, unit) = repair_fused_percent(&num_norm, raw_unit);
    if abs_val == 0.0 {
        return None;
    }
    // Recover dropped decimal point on 4-digit `%` values (e.g. `+1218% Status Duration` -> `+121.8%`)
    if unit.as_deref() == Some("%") && !seen_dot && (500.0..=9999.0).contains(&abs_val) {
        abs_val /= 10.0;
    }
    let value = if sign_positive { abs_val } else { -abs_val };
    let label = sanitize_trait_label(label_part);

    // Note: allow empty/short label if wrapped onto the next line (continuation lines will append it!)
    Some(ParsedStat {
        value,
        positive: sign_positive,
        sign_explicit: true,
        unit,
        raw_label: label,
        riven_attr_slug: None,
        riven_attr_name: None,
    })
}

/// Known Warframe trait aliases that differ slightly between in-game text and Warframe.market names.
const TRAIT_ALIASES: &[(&str, &str)] = &[
    ("attack speed", "fire rate"),
    ("ammo max", "ammo maximum"),
    ("damage to corpus", "damage vs corpus"),
    ("damage to grineer", "damage vs grineer"),
    ("damage to infested", "damage vs infested"),
    ("damage to orokin", "damage vs orokin"),
    ("electric", "electricity"),
    ("chance to gain additional combo count", "additional combo count chance"),
    ("chance to gain extra combo count", "additional combo count chance"),
    ("additional combo count", "additional combo count chance"),
    ("slide attack critical chance", "critical chance on slide attack"),
    ("critical chance for slide attack", "critical chance on slide attack"),
    ("melee damage", "damage"),
    ("weapon recoil", "recoil"),
    ("weakpoint damage", "weak point damage"),
];

fn normalize_attr_words(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn match_riven_attribute(
    raw_label: &str,
    riven_attrs: &[CachedRivenAttribute],
) -> Option<(String, String)> {
    let cleaned = normalize_attr_words(&sanitize_trait_label(raw_label));

    if cleaned.len() < 3 {
        return None;
    }

    // Fast-path for Warframe faction damage stats (handles both "Damage to ..." and
    // "Damage vs. ..." as well as cursor-clipped/garbled tails like "Damage to Infest",
    // "Damage to Infec", "Damage to Inf", or "Damage to Grinee")!
    let faction_target = if cleaned.contains("damage") || cleaned.contains("dmg") {
        if cleaned.contains("infest")
            || cleaned.contains("infec")
            || cleaned.contains("infe")
            || cleaned.ends_with(" inf")
        {
            Some(("infested", "damage_vs_infested", "Damage to Infested"))
        } else if cleaned.contains("grineer")
            || cleaned.contains("grinee")
            || cleaned.contains("grine")
            || cleaned.ends_with(" grin")
        {
            Some(("grineer", "damage_vs_grineer", "Damage to Grineer"))
        } else if cleaned.contains("corpus")
            || cleaned.contains("corpu")
            || cleaned.ends_with(" corp")
        {
            Some(("corpus", "damage_vs_corpus", "Damage to Corpus"))
        } else {
            None
        }
    } else {
        None
    };

    if let Some((faction_kw, default_slug, default_name)) = faction_target {
        if let Some(attr) = riven_attrs.iter().find(|a| {
            let slug_l = a.slug.to_lowercase();
            let name_l = a.name.to_lowercase();
            slug_l == default_slug
                || (slug_l.contains("damage") && slug_l.contains(faction_kw))
                || (name_l.contains("damage") && name_l.contains(faction_kw))
        }) {
            return Some((attr.slug.clone(), attr.name.clone()));
        }
        return Some((default_slug.to_string(), default_name.to_string()));
    }

    // Fast-path for Warframe 2026 Spliced Combined Elements & Weak Point Damage
    if cleaned == "weak point damage" || cleaned == "weakpoint damage" {
        if let Some(attr) = riven_attrs.iter().find(|a| {
            let slug_l = a.slug.to_lowercase();
            let name_l = normalize_attr_words(&a.name);
            slug_l == "weak_point_damage"
                || (name_l.contains("weak")
                    && name_l.contains("damage")
                    && !name_l.contains("critical"))
        }) {
            return Some((attr.slug.clone(), attr.name.clone()));
        }
        return Some(("weak_point_damage".into(), "Weak Point Damage".into()));
    }

    let spliced_target = match cleaned.as_str() {
        "viral" | "viral damage" => Some(("viral", "viral_damage", "Viral")),
        "corrosive" | "corrosive damage" => Some(("corrosive", "corrosive_damage", "Corrosive")),
        "radiation" | "radiation damage" => Some(("radiation", "radiation_damage", "Radiation")),
        "magnetic" | "magnetic damage" => Some(("magnetic", "magnetic_damage", "Magnetic")),
        "gas" | "gas damage" => Some(("gas", "gas_damage", "Gas")),
        "blast" | "blast damage" => Some(("blast", "blast_damage", "Blast")),
        _ => None,
    };
    if let Some((kw, default_slug, default_name)) = spliced_target {
        if let Some(attr) = riven_attrs.iter().find(|a| {
            let slug_l = a.slug.to_lowercase();
            let name_l = normalize_attr_words(&a.name);
            slug_l == default_slug
                || slug_l == kw
                || name_l == kw
                || name_l == format!("{kw} damage")
        }) {
            return Some((attr.slug.clone(), attr.name.clone()));
        }
        return Some((default_slug.to_string(), default_name.to_string()));
    }

/// Canonical fallback table of all Warframe.market Riven attributes so OCR stat values and
/// negative stats NEVER vanish even if the local `riven_attributes` SQLite table is still empty.
const CANONICAL_RIVEN_ATTRS: &[(&str, &str)] = &[
    ("base_damage_/_melee_damage", "Damage"),
    ("multishot", "Multishot"),
    ("critical_chance", "Critical Chance"),
    ("critical_damage", "Critical Damage"),
    ("fire_rate_/_attack_speed", "Fire Rate / Attack Speed"),
    ("status_chance", "Status Chance"),
    ("status_duration", "Status Duration"),
    ("status_damage", "Status Damage"),
    ("impact_damage", "Impact"),
    ("puncture_damage", "Puncture"),
    ("slash_damage", "Slash"),
    ("heat_damage", "Heat"),
    ("cold_damage", "Cold"),
    ("electric_damage", "Electricity"),
    ("toxin_damage", "Toxin"),
    ("viral_damage", "Viral"),
    ("corrosive_damage", "Corrosive"),
    ("radiation_damage", "Radiation"),
    ("magnetic_damage", "Magnetic"),
    ("gas_damage", "Gas"),
    ("blast_damage", "Blast"),
    ("magazine_capacity", "Magazine Capacity"),
    ("ammo_maximum", "Ammo Maximum"),
    ("ammo_efficiency", "Ammo Efficiency"),
    ("reload_speed", "Reload Speed"),
    ("recoil", "Weapon Recoil"),
    ("projectile_speed", "Projectile Speed"),
    ("zoom", "Zoom"),
    ("punch_through", "Punch Through"),
    ("range", "Range"),
    ("combo_duration", "Combo Duration"),
    ("chance_to_gain_combo_count", "Additional Combo Count Chance"),
    ("finisher_damage", "Finisher Damage"),
    ("channeling_damage", "Initial Combo"),
    ("channeling_efficiency", "Heavy Attack Efficiency"),
    ("critical_chance_on_slide_attack", "Critical Chance on Slide Attack"),
    ("weak_point_damage", "Weak Point Damage"),
    ("weak_point_critical_chance", "Weak Point Critical Chance"),
    ("damage_vs_grineer", "Damage to Grineer"),
    ("damage_vs_corpus", "Damage to Corpus"),
    ("damage_vs_infested", "Damage to Infested"),
    ("damage_vs_orokin", "Damage to Orokin"),
    ("damage_vs_techrot", "Damage to Techrot"),
    ("damage_vs_scaldra", "Damage to Scaldra"),
];

    let aliased = TRAIT_ALIASES
        .iter()
        .find(|(alias, _)| *alias == cleaned)
        .map(|(_, canon)| (*canon).to_string())
        .unwrap_or_else(|| cleaned.clone());

    if !riven_attrs.is_empty() {
        let mut best: Option<(f64, &CachedRivenAttribute)> = None;
        for attr in riven_attrs {
            let target = normalize_attr_words(&attr.name);
            let slug_words = normalize_attr_words(&attr.slug);
            let crit_mismatch =
                target.contains("crit") != (aliased.contains("crit") || cleaned.contains("crit"));
            let score = if aliased == target
                || cleaned == target
                || aliased == slug_words
                || cleaned == slug_words
            {
                1.0
            } else if !crit_mismatch
                && aliased.len() >= 5
                && (aliased.contains(&target)
                    || target.contains(&aliased)
                    || cleaned.contains(&target)
                    || target.contains(&cleaned))
            {
                0.93
            } else if crit_mismatch {
                0.0
            } else {
                jaro_winkler(&aliased, &target)
                    .max(jaro_winkler(&cleaned, &target))
                    .max(jaro_winkler(&aliased, &slug_words))
            };
            if score >= 0.86 && best.map(|(s, _)| score > s).unwrap_or(true) {
                best = Some((score, attr));
            }
        }

        if let Some((_, a)) = best {
            return Some((a.slug.clone(), a.name.clone()));
        }
    }

    // Fallback against canonical Warframe Riven attributes when SQLite catalog is empty or incomplete
    let mut best_fb: Option<(f64, &str, &str)> = None;
    for &(slug, name) in CANONICAL_RIVEN_ATTRS {
        let target = normalize_attr_words(name);
        let slug_words = normalize_attr_words(slug);
        let crit_mismatch =
            target.contains("crit") != (aliased.contains("crit") || cleaned.contains("crit"));
        let score = if aliased == target
            || cleaned == target
            || aliased == slug_words
            || cleaned == slug_words
        {
            1.0
        } else if !crit_mismatch
            && aliased.len() >= 5
            && (aliased.contains(&target)
                || target.contains(&aliased)
                || cleaned.contains(&target)
                || target.contains(&cleaned))
        {
            0.93
        } else if crit_mismatch {
            0.0
        } else {
            jaro_winkler(&aliased, &target)
                .max(jaro_winkler(&cleaned, &target))
                .max(jaro_winkler(&aliased, &slug_words))
        };
        if score >= 0.86 && best_fb.map(|(s, _, _)| score > s).unwrap_or(true) {
            best_fb = Some((score, slug, name));
        }
    }

    best_fb.map(|(_, s, n)| (s.to_string(), n.to_string()))
}

pub fn finalize_stat(mut stat: ParsedStat, riven_attrs: &[CachedRivenAttribute]) -> Option<ParsedStat> {
    stat.raw_label = sanitize_trait_label(&stat.raw_label);
    if stat.raw_label.len() < 3 {
        return None;
    }

    // Multiplicative `x` stats on Warframe cards must describe damage (guards against `(x2 for Heavy Attacks)`).
    if stat.unit.as_deref() == Some("x") {
        let lower = stat.raw_label.to_lowercase();
        if !lower.contains("damage")
            && !lower.contains("dmg")
            && !lower.contains("infest")
            && !lower.contains("grineer")
            && !lower.contains("corpus")
        {
            return None;
        }
    }

    if let Some((slug, name)) = match_riven_attribute(&stat.raw_label, riven_attrs) {
        // Warframe Weapon Recoil polarity inversion (RivenLens parser.py line 511):
        // `-50% Weapon Recoil` is POSITIVE (less recoil = good!), `+50% Recoil` is NEGATIVE!
        if slug == "recoil" || name.to_lowercase().contains("recoil") {
            stat.positive = !stat.positive;
        }
        // Guard against cursor-clipped percentage stats (e.g. `+1 Critical Damage` where `09.5%`
        // was occluded): for percentage-only Riven stats, a tiny unitless value <= 3 is a clip
        // artifact — zero it so the overlay searches "any value" instead of filtering around `1%`.
        let is_flat_or_mult = matches!(
            slug.as_str(),
            "punch_through"
                | "range"
                | "combo_duration"
                | "channeling_damage"
                | "damage_vs_grineer"
                | "damage_vs_corpus"
                | "damage_vs_infested"
        );
        if !is_flat_or_mult && stat.unit.is_none() && stat.value.abs() <= 3.0 {
            stat.value = 0.0;
        }

        stat.riven_attr_slug = Some(slug);
        stat.riven_attr_name = Some(name);
    } else if stat.raw_label.to_lowercase().contains("recoil") {
        stat.positive = !stat.positive;
    }

    Some(stat)
}

