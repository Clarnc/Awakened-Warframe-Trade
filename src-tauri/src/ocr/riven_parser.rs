use strsim::jaro_winkler;

use crate::market::{CachedRivenAttribute, CachedRivenWeapon};
use crate::ocr::mod_parser::{clean_warframe_text, join_title_lines};
use crate::ocr::ParsedStat;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RivenDetectedStat {
    pub slug: String,
    pub name: String,
    pub positive: bool,
    pub value: Option<f64>,
    pub unit: Option<String>,
    /// `"both"` (confirmed by Name + OCR), `"name"` (Layer 1 name decoder), or `"ocr"` (Layer 2 OCR).
    pub source: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedRiven {
    pub weapon_slug: Option<String>,
    pub weapon_name: Option<String>,
    pub riven_name: String,
    pub mastery_rank: Option<u32>,
    /// Re-roll count (e.g. `70` or `154`) read from the bottom-right of the Riven card.
    pub re_rolls: Option<u32>,
    /// Mod rank (0..=8) detected directly from the cyan rank pips below the MR footer.
    pub mod_rank: Option<u32>,
    /// Positive stats decoded purely from the Riven name (Layer 1 — wiki.warframe.com/w/Riven_Mods).
    pub name_stats: Vec<RivenDetectedStat>,
    /// Combined Layer 1 (Name) + Layer 2 (OCR numbers & negative trait).
    pub stats: Vec<RivenDetectedStat>,
}

struct AffixDef {
    prefix: &'static str,
    suffix: &'static str,
    default_slug: &'static str,
    default_name: &'static str,
    melee_only: bool,
    gun_only: bool,
}

/// Complete Warframe Riven Prefix/Core/Suffix affix table from https://wiki.warframe.com/w/Riven_Mods
const WIKI_RIVEN_AFFIXES: &[AffixDef] = &[
    AffixDef { prefix: "visi", suffix: "ata", default_slug: "base_damage_/_melee_damage", default_name: "Damage", melee_only: false, gun_only: false },
    AffixDef { prefix: "sati", suffix: "can", default_slug: "multishot", default_name: "Multishot", melee_only: false, gun_only: true },
    AffixDef { prefix: "crita", suffix: "cron", default_slug: "critical_chance", default_name: "Critical Chance", melee_only: false, gun_only: false },
    AffixDef { prefix: "acri", suffix: "tis", default_slug: "critical_damage", default_name: "Critical Damage", melee_only: false, gun_only: false },
    AffixDef { prefix: "croni", suffix: "dra", default_slug: "fire_rate_/_attack_speed", default_name: "Fire Rate / Attack Speed", melee_only: false, gun_only: false },
    AffixDef { prefix: "hexa", suffix: "dex", default_slug: "status_chance", default_name: "Status Chance", melee_only: false, gun_only: false },
    AffixDef { prefix: "deci", suffix: "des", default_slug: "status_duration", default_name: "Status Duration", melee_only: false, gun_only: false },
    AffixDef { prefix: "magna", suffix: "ton", default_slug: "impact_damage", default_name: "Impact", melee_only: false, gun_only: false },
    AffixDef { prefix: "insi", suffix: "cak", default_slug: "puncture_damage", default_name: "Puncture", melee_only: false, gun_only: false },
    AffixDef { prefix: "sci", suffix: "sus", default_slug: "slash_damage", default_name: "Slash", melee_only: false, gun_only: false },
    AffixDef { prefix: "igni", suffix: "pha", default_slug: "heat_damage", default_name: "Heat", melee_only: false, gun_only: false },
    AffixDef { prefix: "geli", suffix: "do", default_slug: "cold_damage", default_name: "Cold", melee_only: false, gun_only: false },
    AffixDef { prefix: "vexi", suffix: "tio", default_slug: "electric_damage", default_name: "Electricity", melee_only: false, gun_only: false },
    AffixDef { prefix: "toxi", suffix: "tox", default_slug: "toxin_damage", default_name: "Toxin", melee_only: false, gun_only: false },
    AffixDef { prefix: "argi", suffix: "con", default_slug: "damage_vs_grineer", default_name: "Damage to Grineer", melee_only: false, gun_only: false },
    AffixDef { prefix: "manti", suffix: "tron", default_slug: "damage_vs_corpus", default_name: "Damage to Corpus", melee_only: false, gun_only: false },
    AffixDef { prefix: "pura", suffix: "ada", default_slug: "damage_vs_infested", default_name: "Damage to Infested", melee_only: false, gun_only: false },
    AffixDef { prefix: "arma", suffix: "tin", default_slug: "magazine_capacity", default_name: "Magazine Capacity", melee_only: false, gun_only: true },
    AffixDef { prefix: "ampi", suffix: "bin", default_slug: "ammo_maximum", default_name: "Ammo Maximum", melee_only: false, gun_only: true },
    AffixDef { prefix: "feva", suffix: "tak", default_slug: "reload_speed", default_name: "Reload Speed", melee_only: false, gun_only: true },
    AffixDef { prefix: "zeti", suffix: "mag", default_slug: "recoil", default_name: "Weapon Recoil", melee_only: false, gun_only: true },
    AffixDef { prefix: "conci", suffix: "nak", default_slug: "projectile_speed", default_name: "Projectile Speed", melee_only: false, gun_only: true },
    AffixDef { prefix: "hera", suffix: "lis", default_slug: "zoom", default_name: "Zoom", melee_only: false, gun_only: true },
    AffixDef { prefix: "lexi", suffix: "nok", default_slug: "punch_through", default_name: "Punch Through", melee_only: false, gun_only: true },
    AffixDef { prefix: "locti", suffix: "tor", default_slug: "range", default_name: "Range", melee_only: true, gun_only: false },
    AffixDef { prefix: "tempi", suffix: "nem", default_slug: "combo_duration", default_name: "Combo Duration", melee_only: true, gun_only: false },
    AffixDef { prefix: "forti", suffix: "us", default_slug: "chance_to_gain_combo_count", default_name: "Additional Combo Count Chance", melee_only: true, gun_only: false },
    AffixDef { prefix: "exi", suffix: "cta", default_slug: "finisher_damage", default_name: "Finisher Damage", melee_only: true, gun_only: false },
    AffixDef { prefix: "tori", suffix: "bo", default_slug: "channeling_damage", default_name: "Initial Combo", melee_only: true, gun_only: false },
    AffixDef { prefix: "uti", suffix: "tia", default_slug: "channeling_efficiency", default_name: "Heavy Attack Efficiency", melee_only: true, gun_only: false },
    AffixDef { prefix: "pleci", suffix: "nent", default_slug: "critical_chance_on_slide_attack", default_name: "Critical Chance on Slide Attack", melee_only: true, gun_only: false },
    AffixDef { prefix: "parci", suffix: "par", default_slug: "ammo_efficiency", default_name: "Ammo Efficiency", melee_only: false, gun_only: true },
    // Warframe 2026 Riven Splicing combined-element & Weak Point Damage affixes
    AffixDef { prefix: "cari", suffix: "sco", default_slug: "viral_damage", default_name: "Viral", melee_only: false, gun_only: false },
    AffixDef { prefix: "cori", suffix: "or", default_slug: "corrosive_damage", default_name: "Corrosive", melee_only: false, gun_only: false },
    AffixDef { prefix: "fraga", suffix: "tus", default_slug: "blast_damage", default_name: "Blast", melee_only: false, gun_only: false },
    AffixDef { prefix: "cali", suffix: "fel", default_slug: "gas_damage", default_name: "Gas", melee_only: false, gun_only: false },
    AffixDef { prefix: "magni", suffix: "bra", default_slug: "magnetic_damage", default_name: "Magnetic", melee_only: false, gun_only: false },
    AffixDef { prefix: "radi", suffix: "lo", default_slug: "radiation_damage", default_name: "Radiation", melee_only: false, gun_only: false },
    AffixDef { prefix: "eni", suffix: "vo", default_slug: "weak_point_damage", default_name: "Weak Point Damage", melee_only: false, gun_only: true },
];

struct RuntimeAffix {
    prefix: String,
    suffix: String,
    slug: String,
    name: String,
}

fn build_affix_table(
    riven_attrs: &[CachedRivenAttribute],
    is_melee_weapon: Option<bool>,
) -> Vec<RuntimeAffix> {
    let mut table = Vec::new();

    // Prefer exact prefix/suffix/slug from Warframe.market's `/v2/riven/attributes` when cached
    for a in riven_attrs {
        if let (Some(ref pre), Some(ref suf)) = (&a.prefix, &a.suffix) {
            let p = pre.trim().to_lowercase();
            let s = suf.trim().to_lowercase();
            if !p.is_empty() && !s.is_empty() {
                table.push(RuntimeAffix {
                    prefix: p,
                    suffix: s,
                    slug: a.slug.clone(),
                    name: a.name.clone(),
                });
            }
        }
    }

    // Supplement with canonical wiki table (mapping to cached WFM slugs if available)
    for def in WIKI_RIVEN_AFFIXES {
        if let Some(melee) = is_melee_weapon {
            if melee && def.gun_only {
                continue;
            }
            if !melee && def.melee_only {
                continue;
            }
        }
        if table
            .iter()
            .any(|t| t.prefix == def.prefix && t.suffix == def.suffix)
        {
            continue;
        }
        let matched_cached = riven_attrs.iter().find(|a| {
            let name_l = a.name.to_lowercase();
            let def_l = def.default_name.to_lowercase();
            a.slug == def.default_slug
                || name_l == def_l
                || name_l.starts_with(&def_l)
                || a.prefix
                    .as_deref()
                    .map(|p| p.eq_ignore_ascii_case(def.prefix))
                    .unwrap_or(false)
                || a.suffix
                    .as_deref()
                    .map(|s| s.eq_ignore_ascii_case(def.suffix))
                    .unwrap_or(false)
        });
        let (slug, name) = match matched_cached {
            Some(c) => (c.slug.clone(), c.name.clone()),
            None => (def.default_slug.to_string(), def.default_name.to_string()),
        };
        table.push(RuntimeAffix {
            prefix: def.prefix.to_string(),
            suffix: def.suffix.to_string(),
            slug,
            name,
        });
    }

    table
}

/// Joins a Riven Core (`prefix`) + `suffix` accounting for Warframe's vowel elision
/// (e.g. `crita` + `ata` -> `critata`, `pura` + `ada` -> `purada`).
fn join_core_suffix(core: &str, suffix: &str) -> Vec<String> {
    let mut forms = vec![format!("{core}{suffix}")];
    if let (Some(c_last), Some(s_first)) = (core.chars().last(), suffix.chars().next()) {
        if c_last == s_first {
            forms.push(format!("{core}{}", &suffix[s_first.len_utf8()..]));
        }
        // Sometimes trailing 'a'/'i' on core drops before vowel-starting suffix
        if matches!(c_last, 'a' | 'i') && matches!(s_first, 'a' | 'e' | 'i' | 'o' | 'u') {
            forms.push(format!("{}{suffix}", &core[..core.len() - 1]));
        }
    }
    forms
}

fn match_prefix<'a>(token: &str, table: &'a [RuntimeAffix]) -> Option<(f64, &'a RuntimeAffix)> {
    let mut best: Option<(f64, &'a RuntimeAffix)> = None;
    for item in table {
        let score = if token == item.prefix {
            1.0
        } else if token.len().abs_diff(item.prefix.len()) <= 2 {
            jaro_winkler(token, &item.prefix)
        } else {
            0.0
        };
        if score >= 0.84 && best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, item));
        }
    }
    best
}

fn match_core_and_suffix<'a>(
    compound: &str,
    table: &'a [RuntimeAffix],
    exclude_slug: Option<&str>,
) -> Option<(f64, &'a RuntimeAffix, &'a RuntimeAffix)> {
    let mut best: Option<(f64, &'a RuntimeAffix, &'a RuntimeAffix)> = None;

    for core in table {
        if exclude_slug == Some(core.slug.as_str()) {
            continue;
        }
        for suf in table {
            if suf.slug == core.slug || exclude_slug == Some(suf.slug.as_str()) {
                continue;
            }
            for candidate in join_core_suffix(&core.prefix, &suf.suffix) {
                let score = if compound == candidate {
                    1.0
                } else if compound.len().abs_diff(candidate.len()) <= 2 {
                    jaro_winkler(compound, &candidate)
                } else {
                    0.0
                };
                if score >= 0.86 && best.map(|(s, _, _)| score > s).unwrap_or(true) {
                    best = Some((score, core, suf));
                }
            }
        }
    }

    best
}

/// Layer 1: Decodes 2 or 3 positive Riven attributes purely from the Riven's generated suffix name
/// (e.g. `"Sati-toxiata"` -> Multishot, Toxin, Damage; `"Critatis"` -> Critical Chance, Critical Damage).
pub fn decode_riven_name(
    riven_suffix: &str,
    riven_attrs: &[CachedRivenAttribute],
    is_melee_weapon: Option<bool>,
) -> Vec<RivenDetectedStat> {
    let clean: String = riven_suffix
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphabetic() || *c == '-')
        .collect();

    if clean.len() < 5 {
        return Vec::new();
    }

    let table = build_affix_table(riven_attrs, is_melee_weapon);

    // Case A: 3-positive hyphenated format `Prefix-CoreSuffix` (e.g. "sati-toxiata", "cari-cronitis")
    if let Some((left, right)) = clean.split_once('-') {
        let mut out = Vec::new();
        let prefix_match = match_prefix(left, &table);
        let exclude = prefix_match.map(|(_, a)| a.slug.as_str());
        if let Some((_, pre)) = prefix_match {
            out.push(RivenDetectedStat {
                slug: pre.slug.clone(),
                name: pre.name.clone(),
                positive: true,
                value: None,
                unit: None,
                source: "name".into(),
            });
        }
        if let Some((_, core, suf)) = match_core_and_suffix(right, &table, exclude) {
            out.push(RivenDetectedStat {
                slug: core.slug.clone(),
                name: core.name.clone(),
                positive: true,
                value: None,
                unit: None,
                source: "name".into(),
            });
            out.push(RivenDetectedStat {
                slug: suf.slug.clone(),
                name: suf.name.clone(),
                positive: true,
                value: None,
                unit: None,
                source: "name".into(),
            });
        }
        if out.len() >= 2 {
            return out;
        }
    }

    // Case B: 2-positive non-hyphenated format `CoreSuffix` (e.g. "critatis", "visican")
    let compact = clean.replace('-', "");
    if let Some((_, core, suf)) = match_core_and_suffix(&compact, &table, None) {
        return vec![
            RivenDetectedStat {
                slug: core.slug.clone(),
                name: core.name.clone(),
                positive: true,
                value: None,
                unit: None,
                source: "name".into(),
            },
            RivenDetectedStat {
                slug: suf.slug.clone(),
                name: suf.name.clone(),
                positive: true,
                value: None,
                unit: None,
                source: "name".into(),
            },
        ];
    }

    Vec::new()
}

/// Extracts `MR 14` or `Mastery 14` from any card line (tolerating `MR T6` -> `MR 16`, `MR T4` -> `MR 14`).
fn extract_mastery_rank(lines: &[String]) -> Option<u32> {
    for line in lines {
        let upper = line.to_uppercase();
        if let Some(idx) = upper.find("MR") {
            let after = upper[idx + 2..].trim_start();
            let tok: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '|')
                .take(2)
                .map(|c| match c {
                    'T' | 'I' | 'L' | '|' => '1',
                    'O' => '0',
                    other => other,
                })
                .collect();
            let digits: String = tok.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(mr) = digits.parse::<u32>() {
                if (8..=16).contains(&mr) {
                    return Some(mr);
                }
            }
        }
    }
    None
}

/// Extracts re-roll counter (`↻ 70`, `↻ 154`) from the bottom MR row or isolated bottom-right integer.
/// Never confuses `MR 10` itself with `re_rolls = 10`!
pub fn extract_re_rolls(lines: &[String]) -> Option<u32> {
    for line in lines.iter().rev() {
        let clean = clean_warframe_text(line);
        let upper = clean.to_uppercase();

        // Same line as MR footer: e.g. "MR 11  O 70" or "MR 11 154".
        // Always `continue` after handling an MR line so "MR 10" alone never falls through
        // into the standalone number matcher below!
        if let Some(idx) = upper.find("MR") {
            let after_mr = upper[idx + 2..].trim_start();
            let mr_len = after_mr
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .count();
            let rest = &after_mr[mr_len..];
            // Strictly require a separate number token AFTER the MR digits
            if let Some(num_tok) = rest
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty())
                .last()
            {
                if let Ok(rolls) = num_tok.parse::<u32>() {
                    if rolls <= 9999 {
                        return Some(rolls);
                    }
                }
            }
            continue;
        }

        // Standalone roll number on the bottom row (e.g. "70", "↻ 154", "O 154", "Q 42")
        let trimmed = clean.trim();
        let non_digit_prefix: String = trimmed
            .chars()
            .take_while(|c| !c.is_ascii_digit())
            .collect();
        let prefix_trim = non_digit_prefix.trim();
        let prefix_upper = prefix_trim.to_uppercase();
        // Skip sign/rank/MR prefixes (`+`, `-`, `x`, `R`, `MR`) so stats or MR never match
        if matches!(prefix_upper.as_str(), "MR" | "R" | "+" | "-" | "X") {
            continue;
        }
        let rest_digits = trimmed[non_digit_prefix.len()..].trim();
        if prefix_trim.chars().count() <= 2
            && !rest_digits.is_empty()
            && rest_digits.chars().all(|c| c.is_ascii_digit())
        {
            if let Ok(rolls) = rest_digits.parse::<u32>() {
                if (1..=9999).contains(&rolls) {
                    return Some(rolls);
                }
            }
        }
    }
    None
}

/// Full 2-layer Riven parser combining:
/// - **Layer 1**: Weapon detection + Riven name affix decoding (`wiki.warframe.com/w/Riven_Mods`)
/// - **Layer 2**: Pure OCR `+`/`-`/`x` stat extraction (numeric values, negative trait, MR, re-rolls)
pub fn parse_riven_card(
    title_lines: &[String],
    all_card_lines: &[String],
    ocr_stats: &[ParsedStat],
    riven_weapons: &[CachedRivenWeapon],
    riven_attrs: &[CachedRivenAttribute],
    is_riven_border: bool,
) -> Option<ParsedRiven> {
    let full_title = join_title_lines(title_lines);
    let full_title_lower = full_title.to_lowercase();

    // 1. Try matching a cached Riven weapon at the start of the title (longest match first so
    //    "Ack & Brunt" beats shorter substrings).
    let mut matched_weapon: Option<&CachedRivenWeapon> = None;
    let mut suffix_candidate = String::new();

    let mut sorted_weapons: Vec<&CachedRivenWeapon> = riven_weapons.iter().collect();
    sorted_weapons.sort_by(|a, b| b.name.len().cmp(&a.name.len()));

    for w in &sorted_weapons {
        let w_lower = w.name.to_lowercase();
        if w_lower.len() < 3 {
            continue;
        }
        if full_title_lower.starts_with(&w_lower) && full_title_lower.len() > w_lower.len() + 2 {
            let rest = full_title[w.name.len()..].trim();
            if !rest.is_empty()
                && !rest.to_lowercase().starts_with("prime")
                && !rest.to_lowercase().starts_with("blueprint")
            {
                // Keep only the Riven suffix token (e.g. `"Acri-enica"` from `"Acri-enica 5. Critical Damage"`)
                let first_tok = rest.split_whitespace().next().unwrap_or(rest);
                let clean_first: String = first_tok
                    .chars()
                    .filter(|c| c.is_ascii_alphabetic() || *c == '-')
                    .collect();
                matched_weapon = Some(w);
                suffix_candidate = if clean_first.len() >= 5 {
                    clean_first
                } else {
                    rest.to_string()
                };
                break;
            }
        }
    }

    // 2. If cursor occluded part of the weapon name, look for a hyphenated Riven affix token
    //    (e.g. "Sati-toxiata", "Eni-satitis", "Cari-cronitis") in the joined title or card lines.
    if suffix_candidate.is_empty() {
        let mut search_pool: Vec<String> = vec![full_title.clone()];
        search_pool.extend(title_lines.iter().map(|s| clean_warframe_text(s)));
        if title_lines.is_empty() {
            search_pool.extend(all_card_lines.iter().map(|s| clean_warframe_text(s)));
        }
        for line in &search_pool {
            for token in line.split_whitespace() {
                if token.contains('-') && token.len() >= 7 {
                    let clean_tok: String = token
                        .chars()
                        .filter(|c| c.is_ascii_alphabetic() || *c == '-')
                        .collect();
                    if clean_tok.contains('-') && clean_tok.len() >= 7 {
                        let decoded = decode_riven_name(&clean_tok, riven_attrs, None);
                        if decoded.len() >= 2 {
                            suffix_candidate = clean_tok;
                            // Try fuzzy-matching whatever precedes this token as the weapon name
                            let before = line.split(token).next().unwrap_or("").trim().to_lowercase();
                            if before.len() >= 3 {
                                let mut best_w: Option<(f64, &CachedRivenWeapon)> = None;
                                for w in &sorted_weapons {
                                    let s = jaro_winkler(&before, &w.name.to_lowercase());
                                    if s >= 0.84 && best_w.map(|(bs, _)| s > bs).unwrap_or(true) {
                                        best_w = Some((s, w));
                                    }
                                }
                                matched_weapon = best_w.map(|(_, w)| w);
                            }
                            break;
                        }
                    }
                }
            }
            if !suffix_candidate.is_empty() {
                break;
            }
        }
    }

    let is_melee = matched_weapon
        .and_then(|w| w.riven_type.as_deref())
        .map(|t| t.eq_ignore_ascii_case("melee") || t.eq_ignore_ascii_case("zaw"));

    // Layer 1: Decode positive stats from the Riven suffix name
    let name_stats = if !suffix_candidate.is_empty() {
        decode_riven_name(&suffix_candidate, riven_attrs, is_melee)
    } else {
        Vec::new()
    };

    let mastery_rank = extract_mastery_rank(all_card_lines);
    let re_rolls = extract_re_rolls(all_card_lines);
    let mapped_ocr_count = ocr_stats
        .iter()
        .filter(|s| s.riven_attr_slug.is_some())
        .count();

    // Must have strong Riven evidence (purple Riven border + stats, decoded name stats,
    // weapon+suffix+stats, OR MR + >=2 Riven stats)
    let is_confident_riven = name_stats.len() >= 2
        || (matched_weapon.is_some() && !suffix_candidate.is_empty() && mapped_ocr_count >= 2)
        || (mastery_rank.is_some() && mapped_ocr_count >= 2)
        || (is_riven_border && (mapped_ocr_count >= 2 || mastery_rank.is_some()));

    if !is_confident_riven {
        return None;
    }

    // Fuse Layer 1 (Name) + Layer 2 (OCR numbers + negative stat) WITHOUT ever producing
    // abnormal Rivens (>3 positive stats or >1 negative stat) or letting fuzzy name misreads
    // inject bogus stats on top of valid OCR stats.
    let expected_positives: usize = if suffix_candidate.contains('-') { 3 } else { 2 };

    // 1. Collect clean, deduplicated Layer 2 (OCR) positive and negative stats first.
    //    When OCR clipped the leading `-` on the bottom negative stat (`sign_explicit == false`,
    //    e.g. `118.4% Slash` on `Boar Deci-satilox` or `67.3% Slash` on `Dual Coda Torxica Cronican`),
    //    infer that it is the NEGATIVE stat if:
    //      - `name_stats` decoded >= 2 positives, at least 1 other OCR stat agrees with `name_stats`,
    //        and this signless stat is NOT in `name_stats`, OR
    //      - we already collected `expected_positives` positive stats!
    let mut ocr_positives: Vec<RivenDetectedStat> = Vec::new();
    let mut ocr_negative: Option<RivenDetectedStat> = None;

    let pre_name_agreements = ocr_stats
        .iter()
        .filter(|s| {
            s.riven_attr_slug
                .as_deref()
                .map(|sl| name_stats.iter().any(|ns| ns.slug == sl))
                .unwrap_or(false)
        })
        .count();

    let has_explicit_negative = ocr_stats
        .iter()
        .any(|s| s.riven_attr_slug.is_some() && !s.positive);
    let last_mapped_idx = ocr_stats
        .iter()
        .rposition(|s| s.riven_attr_slug.is_some());

    for (idx, st) in ocr_stats.iter().enumerate() {
        let Some(ref slug) = st.riven_attr_slug else {
            continue;
        };
        let label = st
            .riven_attr_name
            .clone()
            .unwrap_or_else(|| st.raw_label.clone());

        // On Warframe Riven cards, a negative trait is ALWAYS the very last stat line.
        // Only infer negative polarity on a signless stat when it is the last stat AND no
        // explicit negative already exists on the card!
        let mut is_positive = st.positive;
        if is_positive
            && !st.sign_explicit
            && !has_explicit_negative
            && Some(idx) == last_mapped_idx
        {
            let excluded_by_name = name_stats.len() >= 2
                && pre_name_agreements >= 1
                && !name_stats.iter().any(|ns| ns.slug == *slug);
            let past_expected_positives = ocr_positives.len() >= expected_positives;
            if excluded_by_name || past_expected_positives {
                is_positive = false;
            }
        }

        let opt_val = if st.value.abs() > 1e-6 {
            let v = if !is_positive && st.unit.as_deref() != Some("x") {
                -st.value.abs()
            } else {
                st.value
            };
            Some(v)
        } else {
            None
        };

        if is_positive {
            if !ocr_positives.iter().any(|m| m.slug == *slug) && ocr_positives.len() < 3 {
                ocr_positives.push(RivenDetectedStat {
                    slug: slug.clone(),
                    name: label,
                    positive: true,
                    value: opt_val,
                    unit: st.unit.clone(),
                    source: "ocr".into(),
                });
            }
        } else if ocr_negative.is_none() {
            ocr_negative = Some(RivenDetectedStat {
                slug: slug.clone(),
                name: label,
                positive: false,
                value: opt_val,
                unit: st.unit.clone(),
                source: "ocr".into(),
            });
        }
    }

    // 2. Cross-check Layer 1 (Name) against Layer 2 (OCR):
    //    - Confirm any OCR positive stat that also appears in the decoded name (`source = "both"`).
    //    - Only supplement missing positive stats from Layer 1 if:
    //        (a) OCR found fewer than `expected_positives` positive stats, AND
    //        (b) Either OCR found 0 positives OR at least 1 Layer 1 stat agrees with OCR
    //            (preventing a garbled OCR name like "Paradra" from hallucinating unrelated stats).
    let mut name_agreement = 0usize;
    for ocr_pos in &mut ocr_positives {
        if name_stats.iter().any(|ns| ns.slug == ocr_pos.slug) {
            ocr_pos.source = "both".into();
            name_agreement += 1;
        }
    }

    let mut merged: Vec<RivenDetectedStat> = ocr_positives;
    let trust_name_fill =
        merged.is_empty() || (merged.len() < expected_positives && name_agreement >= 1);

    if trust_name_fill {
        for ns in &name_stats {
            if merged.len() >= expected_positives.min(3) {
                break;
            }
            if !merged.iter().any(|m| m.slug == ns.slug) {
                merged.push(ns.clone());
            }
        }
    }

    // Never allow a negative stat with the same slug as a positive stat; append at most 1 negative
    if let Some(neg) = ocr_negative {
        if !merged.iter().any(|m| m.slug == neg.slug) {
            merged.push(neg);
        }
    }

    Some(ParsedRiven {
        weapon_slug: matched_weapon.map(|w| w.slug.clone()),
        weapon_name: matched_weapon.map(|w| w.name.clone()),
        riven_name: if suffix_candidate.is_empty() {
            full_title
        } else {
            suffix_candidate
        },
        mastery_rank,
        re_rolls,
        mod_rank: None,
        name_stats,
        stats: merged,
    })
}
