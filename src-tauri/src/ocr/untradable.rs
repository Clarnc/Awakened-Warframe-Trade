use strsim::jaro_winkler;

use super::ParsedModCard;

pub struct UntradableEntry {
    pub name: &'static str,
    pub category: Option<&'static str>,
    pub stat_keywords: &'static [&'static str],
    /// Unique secondary stat phrase that NO normal tradable variant has (e.g. "dodge speed" on Amalgam Barrel Diffusion).
    pub unique_secondary: Option<&'static str>,
    pub reason: &'static str,
}

const AMALGAM_REASON: &str = "Amalgam mods cannot be traded on Warframe.market";
const UMBRAL_REASON: &str = "Umbral mods (The Sacrifice quest) cannot be traded";
const SACRIFICIAL_REASON: &str = "Sacrificial mods (The Sacrifice quest) cannot be traded";
const LOGIN_MOD_REASON: &str = "Daily Tribute (Login Reward) Primed mods cannot be traded";
const LOGIN_WEAPON_REASON: &str = "Daily Tribute (Login Reward) weapons cannot be traded";
const QUEST_REASON: &str = "Story Quest items cannot be traded";

/// Canonical untradable Warframe mods & items (verified against wiki.warframe.com).
pub const UNTRADABLE_CATALOG: &[UntradableEntry] = &[
    // --- All 9 Amalgam Mods ---
    UntradableEntry {
        name: "Amalgam Serration",
        category: Some("RIFLE"),
        stat_keywords: &["damage", "sprint speed"],
        unique_secondary: Some("sprint speed"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Barrel Diffusion",
        category: Some("PISTOL"),
        stat_keywords: &["multishot", "dodge speed"],
        unique_secondary: Some("dodge speed"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Organ Shatter",
        category: Some("MELEE"),
        stat_keywords: &["critical damage", "heavy attack wind", "wind up"],
        unique_secondary: Some("wind up"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Shotgun Barrage",
        category: Some("SHOTGUN"),
        stat_keywords: &["fire rate", "revive speed"],
        unique_secondary: Some("revive speed"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Argonak Metal Auger",
        category: Some("ARGONAK"),
        stat_keywords: &["punch through", "daggers", "armor", "revealed"],
        unique_secondary: Some("revealed"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Daikyu Target Acquired",
        category: Some("DAIKYU"),
        stat_keywords: &["headshot", "nikana", "life steal", "arrow"],
        unique_secondary: Some("nikana"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Furax Body Count",
        category: Some("FURAX"),
        stat_keywords: &["combo", "fire rate", "secondary", "stagger"],
        unique_secondary: Some("secondary"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Javlok Magazine Warp",
        category: Some("JAVLOK"),
        stat_keywords: &["magazine", "shield", "combo count", "parry"],
        unique_secondary: Some("combo count"),
        reason: AMALGAM_REASON,
    },
    UntradableEntry {
        name: "Amalgam Ripkas True Steel",
        category: Some("RIPKAS"),
        stat_keywords: &["critical chance", "reload speed", "gore"],
        unique_secondary: Some("gore"),
        reason: AMALGAM_REASON,
    },
    // --- Umbral & Sacrificial Mods ---
    UntradableEntry {
        name: "Umbral Intensify",
        category: Some("WARFRAME"),
        stat_keywords: &["ability strength", "tau resistance"],
        unique_secondary: Some("tau resistance"),
        reason: UMBRAL_REASON,
    },
    UntradableEntry {
        name: "Umbral Vitality",
        category: Some("WARFRAME"),
        stat_keywords: &["health", "tau resistance"],
        unique_secondary: Some("tau resistance"),
        reason: UMBRAL_REASON,
    },
    UntradableEntry {
        name: "Umbral Fiber",
        category: Some("WARFRAME"),
        stat_keywords: &["armor", "tau resistance"],
        unique_secondary: Some("tau resistance"),
        reason: UMBRAL_REASON,
    },
    UntradableEntry {
        name: "Sacrificial Pressure",
        category: Some("MELEE"),
        stat_keywords: &["melee damage", "damage to sentients"],
        unique_secondary: Some("sentients"),
        reason: SACRIFICIAL_REASON,
    },
    UntradableEntry {
        name: "Sacrificial Steel",
        category: Some("MELEE"),
        stat_keywords: &["critical chance", "damage to sentients"],
        unique_secondary: Some("sentients"),
        reason: SACRIFICIAL_REASON,
    },
    // --- Daily Tribute Primed Mods ---
    UntradableEntry {
        name: "Primed Sure Footed",
        category: Some("WARFRAME"),
        stat_keywords: &["resist knockdown", "knockdown"],
        unique_secondary: None,
        reason: LOGIN_MOD_REASON,
    },
    UntradableEntry {
        name: "Primed Fury",
        category: Some("MELEE"),
        stat_keywords: &["attack speed"],
        unique_secondary: None,
        reason: LOGIN_MOD_REASON,
    },
    UntradableEntry {
        name: "Primed Vigor",
        category: Some("WARFRAME"),
        stat_keywords: &["shield capacity", "health"],
        unique_secondary: None,
        reason: LOGIN_MOD_REASON,
    },
    UntradableEntry {
        name: "Primed Shred",
        category: Some("RIFLE"),
        stat_keywords: &["fire rate", "punch through"],
        unique_secondary: None,
        reason: LOGIN_MOD_REASON,
    },
    // --- Notable Untradable Quest / Login Weapons & Warframes ---
    UntradableEntry { name: "Zenistar", category: None, stat_keywords: &[], unique_secondary: None, reason: LOGIN_WEAPON_REASON },
    UntradableEntry { name: "Azima", category: None, stat_keywords: &[], unique_secondary: None, reason: LOGIN_WEAPON_REASON },
    UntradableEntry { name: "Zenith", category: None, stat_keywords: &[], unique_secondary: None, reason: LOGIN_WEAPON_REASON },
    UntradableEntry { name: "Sigma & Octantis", category: None, stat_keywords: &[], unique_secondary: None, reason: LOGIN_WEAPON_REASON },
    UntradableEntry { name: "Excalibur Umbra", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Skiajati", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Nataruk", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Grimoire", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Paracesis", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Xoris", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
    UntradableEntry { name: "Broken War", category: None, stat_keywords: &[], unique_secondary: None, reason: QUEST_REASON },
];

fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '&' {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Identifies a canonical untradable Warframe mod/item strictly from the hovered card's
/// isolated column (title + parsed stats + description + category). Always returns the
/// real canonical Warframe name — never raw garbled OCR text.
pub fn match_untradable_card(card: &ParsedModCard) -> Option<(&'static str, &'static str)> {
    let title_norm = normalize(&card.title_lines.join(" "));
    let body_text = {
        let mut parts: Vec<String> = card.stats.iter().map(|s| s.raw_label.clone()).collect();
        parts.extend(card.description_lines.iter().cloned());
        normalize(&parts.join(" "))
    };
    let card_cat = card.category.as_deref().unwrap_or("");

    let mut best: Option<(f64, &'static UntradableEntry)> = None;

    for entry in UNTRADABLE_CATALOG {
        let entry_norm = normalize(entry.name);
        let mut score = 0.0_f64;

        // 1. Title match (strictly from the hovered card's own title lines!)
        if !title_norm.is_empty() {
            if title_norm == entry_norm {
                score += 1.0;
            } else if title_norm.contains(&entry_norm) {
                score += 0.92;
            } else {
                let jw = jaro_winkler(&title_norm, &entry_norm);
                if jw >= 0.86 {
                    score += jw * 0.95;
                } else {
                    // Check word overlap when cursor occluded 1 word (e.g. "amalgam f count" vs "amalgam furax body count")
                    let entry_words: Vec<&str> = entry_norm.split_whitespace().collect();
                    let title_words: Vec<&str> = title_norm.split_whitespace().collect();
                    let shared = entry_words
                        .iter()
                        .filter(|ew| ew.len() >= 4 && title_words.contains(ew))
                        .count();
                    let has_prefix_word = entry_words
                        .first()
                        .map(|first| title_words.contains(first))
                        .unwrap_or(false);
                    if has_prefix_word && shared >= 2 {
                        score += 0.72;
                    } else if has_prefix_word
                        && matches!(
                            entry_words.first().copied(),
                            Some("amalgam" | "umbral" | "sacrificial")
                        )
                    {
                        score += 0.35;
                    }
                }
            }
        }

        // 2. Stat & description keyword signature (crucial when cursor covers the title!)
        let mut kw_hits = 0usize;
        for kw in entry.stat_keywords {
            if body_text.contains(kw) {
                kw_hits += 1;
            }
        }

        let cat_match = entry
            .category
            .map(|c| !card_cat.is_empty() && c == card_cat)
            .unwrap_or(false);

        let has_unique_secondary = entry
            .unique_secondary
            .map(|kw| body_text.contains(kw))
            .unwrap_or(false);

        if !entry.stat_keywords.is_empty() {
            let is_weapon_specific_cat = matches!(
                entry.category,
                Some("ARGONAK" | "DAIKYU" | "FURAX" | "JAVLOK" | "RIPKAS")
            );
            if has_unique_secondary && (kw_hits >= 2 || cat_match) {
                // Decisive secondary stat that normal mod variants do NOT have
                score += 1.05;
            } else if kw_hits >= 2 {
                score += 0.65 + (kw_hits as f64 * 0.12);
                if cat_match {
                    score += 0.25;
                }
            } else if kw_hits >= 1 && cat_match && is_weapon_specific_cat {
                score += 0.90;
            }
        }

        // Require high confidence so tradable mods (like Galvanized Scope or Fury) never false-trigger
        let threshold = if entry.name.starts_with("Primed ") {
            // Primed Fury/Shred/Vigor share stats with regular Fury/Shred/Vigor, so require title match!
            0.90
        } else {
            0.82
        };

        if score >= threshold {
            if best.map(|(s, _)| score > s).unwrap_or(true) {
                best = Some((score, entry));
            }
        }
    }

    best.map(|(_, e)| (e.name, e.reason))
}
