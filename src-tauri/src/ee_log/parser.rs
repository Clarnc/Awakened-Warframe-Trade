use crate::db::AppSettings;
use crate::market::WfmStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameLocationKind {
    Unknown,
    Hub,
    Mission,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EeLogEvent {
    Location {
        kind: GameLocationKind,
        label: String,
    },
    Whisper {
        sender: String,
        message: Option<String>,
    },
    RelicOwnReward {
        item_name: String,
    },
    RelicRewardsReady,
    RelicRewardsClosed,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePresenceState {
    pub state: GameLocationKind,
    pub location_label: String,
    pub wfm_status: Option<String>,
    pub ws_connected: bool,
    pub ee_log_found: bool,
    pub is_afk: bool,
    pub last_updated: Option<String>,
    pub last_error: Option<String>,
}

impl Default for GamePresenceState {
    fn default() -> Self {
        Self {
            state: GameLocationKind::Unknown,
            location_label: "Waiting for Warframe...".to_string(),
            wfm_status: None,
            ws_connected: false,
            ee_log_found: false,
            is_afk: false,
            last_updated: None,
            last_error: None,
        }
    }
}

/// Computes the desired Warframe.market WebSocket presence status from user settings + live game/AFK state.
/// Priority: Do Not Disturb (`invisible`) > AFK Auto-Offline (`invisible`) > Adaptive Hub/Mission > Idle.
pub fn compute_desired_wfm_status(
    settings: &AppSettings,
    presence: &GamePresenceState,
) -> Option<WfmStatus> {
    if settings.dnd_mode {
        return Some(WfmStatus::Invisible);
    }
    if settings.afk_check_enabled && presence.is_afk {
        return Some(WfmStatus::Invisible);
    }
    let manual = match settings.manual_wfm_status.trim().to_lowercase().as_str() {
        "ingame" => Some(WfmStatus::InGame),
        "online" => Some(WfmStatus::Online),
        "invisible" => Some(WfmStatus::Invisible),
        _ => None,
    };
    if settings.adaptive_wfm_status {
        return match presence.state {
            GameLocationKind::Hub => Some(WfmStatus::InGame),
            GameLocationKind::Mission => Some(WfmStatus::Invisible),
            GameLocationKind::Unknown => manual,
        };
    }
    manual
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngameWhisperEvent {
    pub id: String,
    pub sender: String,
    pub message: String,
    pub timestamp: String,
}

/// Cleans trailing Warframe crossplay platform glyphs (PUA chars `U+E000..=U+F8FF`) & control chars.
pub(super) fn clean_player_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| {
            let code = *c as u32;
            let is_pua = (0xE000..=0xF8FF).contains(&code);
            !is_pua && !c.is_control()
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Attempts to parse an incoming whisper / private DM tab event from an `EE.log` line.
/// Warframe prefixes private player whisper tabs with `F` (as opposed to Clan `C`, Alliance `A`,
/// Trade `T_`, Squad `S`, Hub `H_`, Region `R_`).
fn parse_whisper_line(line: &str) -> Option<(String, Option<String>)> {
    for marker in [
        "Adding tab with channel name: ",
        "Added pending tab with channel name: ",
        "ChatRedux::AddTab: Adding tab ",
    ] {
        if let Some(idx) = line.find(marker) {
            let after = line[idx + marker.len()..].trim();
            if let Some(rest) = after.strip_prefix('F') {
                let raw_name = rest
                    .split(" to index")
                    .next()
                    .unwrap_or(rest)
                    .split(|c: char| c == ',' || c == ';' || c == '\r' || c == '\n')
                    .next()
                    .unwrap_or("")
                    .trim();
                let sender = clean_player_name(raw_name);
                // Guard against non-player system/region tokens (while allowing IGNs starting with `_`)
                let looks_like_region_channel = sender.starts_with('_')
                    && sender.chars().filter(|c| *c == '_').count() >= 2
                    && sender
                        .chars()
                        .all(|c| c == '_' || c.is_ascii_uppercase() || c.is_ascii_digit());
                if sender.len() >= 2
                    && sender.len() <= 32
                    && !sender.contains(' ')
                    && !looks_like_region_channel
                    && !sender.eq_ignore_ascii_case("riends")
                    && !sender.eq_ignore_ascii_case("action")
                {
                    return Some((sender, None));
                }
            }
        }
    }

    None
}

/// Maps a hub level path, town name, or `HMSG_JOIN` location token to a clean human-readable Hub label.
fn match_hub_label(text_lower: &str) -> Option<&'static str> {
    const HUB_RULES: &[(&str, &str)] = &[
        ("clandojo", "Clan Dojo"),
        ("/dojo/", "Clan Dojo"),
        ("dojogamerules", "Clan Dojo"),
        ("driftercamp", "Drifter's Camp"),
        ("drifterscamp", "Drifter's Camp"),
        ("backroom", "Backroom (1999)"),
        ("1999mall", "Höllvania Central Mall"),
        ("hollvaniahub", "Höllvania Central Mall"),
        ("centralmall", "Höllvania Central Mall"),
        ("mallhub", "Höllvania Central Mall"),
        ("entratilabhub", "Sanctum Anatomica"),
        ("altdeimoshub", "Sanctum Anatomica"),
        ("sanctumanatomica", "Sanctum Anatomica"),
        ("sanctumhub", "Sanctum Anatomica"),
        ("zarimanhub", "Chrysalith"),
        ("chrysalith", "Chrysalith"),
        ("dormizone", "Dormizone"),
        ("necralisk", "Necralisk"),
        ("deimoshub", "Necralisk"),
        ("fortuna", "Fortuna"),
        ("solarishub", "Fortuna"),
        ("venushub", "Fortuna"),
        ("cetus", "Cetus"),
        ("eidolonhub", "Cetus"),
        ("maroo", "Maroo's Bazaar"),
        ("bazaar", "Maroo's Bazaar"),
        ("ironwake", "Iron Wake"),
        ("tennohub", "Relay"),
        ("syndicatehub", "Relay"),
        ("/relay/", "Relay"),
        ("relayhub", "Relay"),
        ("mercuryhub", "Relay"),
        ("earthhub", "Relay"),
        ("saturnhub", "Relay"),
        ("plutohub", "Relay"),
        ("playership", "Orbiter"),
        ("lisetinterior", "Orbiter"),
        ("orbiter", "Orbiter"),
    ];

    for &(needle, label) in HUB_RULES {
        if text_lower.contains(needle) {
            return Some(label);
        }
    }
    None
}

/// Returns true for non-gameplay background/UI/portrait/loading regions that MUST be ignored
/// when they appear on `RegionMgrImpl::SetLevel` or `StreamRegion`.
fn is_non_gameplay_region(path_lower: &str) -> bool {
    path_lower.contains("solarmap")
        || path_lower.contains("/episodes/")
        || path_lower.contains("/lore/")
        || path_lower.contains("/prefabs/")
        || path_lower.contains("diorama")
        || path_lower.contains("portrait")
        || path_lower.contains("inflight")
        || path_lower.contains("missionend")
        || path_lower.contains("loadingscreen")
        || path_lower.contains("preview")
}

/// Formats an ALL-CAPS mission name like `"TUVUL COMMONS"` into `"Tuvul Commons"`.
fn title_case_mission(raw: &str) -> String {
    raw.split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_uppercase().to_string();
                    s.push_str(&chars.as_str().to_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Converts a Warframe `/Lotus/.../DualZorenPrimeBlade` reward path into `"Dual Zoren Prime Blade"`.
fn parse_lotus_reward_path(raw_path: &str) -> Option<String> {
    let trimmed = raw_path.trim().trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
    let tail = trimmed.rsplit('/').next()?.trim();
    if tail.len() < 4 {
        return None;
    }
    let mut out = String::with_capacity(tail.len() + 6);
    for (idx, ch) in tail.chars().enumerate() {
        if idx > 0 && ch.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(ch);
    }
    let cleaned = out.trim().to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Parses a single `EE.log` line into a verified Hub/Mission transition, Whisper, or Relic event.
///
/// Explicitly ignores false-positive traps confirmed in real 2026 `EE.log` captures:
/// - Star Chart hovers (`MapRedux::NodeRollOver`, `Location: MercuryHUB` Baro check, `SolarMap.level`)
/// - Loading screens (`LisetInFlight*.level`), portraits (`/Lore/*Portrait.level`), EndOfMatch (`MissionEndA.level`)
/// - Mission return-target setup (`SetReturnToLobbyLevelArgs`, `Hub level name:` logged while entering a mission)
/// - `Hub.lua: Initializing UI triggers` & `Background.lua: return to ship: initial sync`
pub fn parse_ee_log_line(line: &str) -> Option<EeLogEvent> {
    if line.len() < 12 {
        return None;
    }

    // 1. Incoming private whisper tab (`ChatRedux::AddTab: Adding tab with channel name: F<Name>`)
    if line.contains("ChatRedux") {
        if let Some((sender, message)) = parse_whisper_line(line) {
            return Some(EeLogEvent::Whisper { sender, message });
        }
    }

    // 1b. Void Fissure Relic Reward Screen lifecycle (`VoidProjections:` / `ProjectionRewardChoice.lua`)
    if line.contains("VoidProjections:") {
        if let Some(idx) = line.find("gets reward ") {
            let path = line[idx + "gets reward ".len()..].trim();
            if let Some(item_name) = parse_lotus_reward_path(path) {
                return Some(EeLogEvent::RelicOwnReward { item_name });
            }
        }
        if line.contains("has reward info for all players now") {
            return Some(EeLogEvent::RelicRewardsReady);
        }
    }
    if line.contains("ProjectionRewardChoice.lua: Got rewards") {
        return Some(EeLogEvent::RelicRewardsReady);
    }
    if let Some(idx) = line.find("ProjectionsCountdown.lua: Initialize timer nil") {
        let tail = line[idx + "ProjectionsCountdown.lua: Initialize timer nil".len()..].trim();
        if tail.parse::<u32>().ok().map(|secs| secs > 0).unwrap_or(false) {
            return Some(EeLogEvent::RelicRewardsReady);
        }
    }
    if line.contains("ProjectionRewardChoice.lua: Relic reward screen shut down")
        || line.contains("ProjectionRewardChoice.lua: Selection countdown done")
    {
        return Some(EeLogEvent::RelicRewardsClosed);
    }

    // Explicitly ignore lines known to be Star Chart UI, return-target args, or background portraits
    if line.contains("MapRedux.lua")
        || line.contains("SetReturnToLobbyLevelArgs")
        || line.contains("Starting new background region:")
        || line.contains("OnLoginComplete")
        || line.contains("Hub.lua: Initializing UI triggers")
        || line.contains("SetSquadHostHubLevelName")
    {
        return None;
    }

    // 2. GOLD-STANDARD SIGNAL #1: `Sys [Info]: Loading game rules: <RulesClass>`
    //    Fires reliably on EVERY real zone load, including seamless Hub -> Mission transitions!
    if let Some(idx) = line.find("Loading game rules:") {
        let rules = line[idx + "Loading game rules:".len()..].trim();
        let rules_l = rules.to_ascii_lowercase();
        if rules_l.contains("frontendgamerules") {
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Hub,
                label: "Orbiter".to_string(),
            });
        }
        if rules_l.contains("dojogamerules") {
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Hub,
                label: "Clan Dojo".to_string(),
            });
        }
        if rules_l.contains("hubgamerules") {
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Hub,
                label: "Hub".to_string(),
            });
        }
        if rules == "LotusGameRules"
            || rules_l.contains("survivalgamerules")
            || rules_l.contains("defensegamerules")
            || rules_l.contains("exterminategamerules")
            || rules_l.contains("railjackgamerules")
            || rules_l.contains("duvirigamerules")
        {
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Mission,
                label: "Mission".to_string(),
            });
        }
    }

    // 3. GOLD-STANDARD SIGNAL #2: Specific Hub Town identification
    //    `Game [Info]: Init town game rules - hub level name: EntratiLabHub_HUB`
    if let Some(idx) = line.find("Init town game rules - hub level name:") {
        let hub_name = line[idx + "Init town game rules - hub level name:".len()..].trim();
        let label = match_hub_label(&hub_name.to_ascii_lowercase()).unwrap_or("Hub");
        return Some(EeLogEvent::Location {
            kind: GameLocationKind::Hub,
            label: label.to_string(),
        });
    }

    //    `Sys [Info]: LotusHub HMSG_JOIN: channel=ALTDEIMOSHUB_EU_EN_0, ..., location=AltDeimosHub`
    if line.contains("LotusHub HMSG_JOIN:") {
        let label = match_hub_label(&line.to_ascii_lowercase()).unwrap_or("Hub");
        return Some(EeLogEvent::Location {
            kind: GameLocationKind::Hub,
            label: label.to_string(),
        });
    }

    //    `Script [Info]: Hub.lua: Location <Loc>` — emits generic `"Hub"` for `"DeimosHub"` since
    //    both Necralisk and Sanctum Anatomica log `DeimosHub` here before `HMSG_JOIN` distinguishes them.
    if let Some(idx) = line.find("Hub.lua: Location ") {
        let loc = line[idx + "Hub.lua: Location ".len()..].trim();
        if !loc.is_empty() {
            let loc_l = loc.to_ascii_lowercase();
            let label = if loc_l == "deimoshub" {
                "Hub"
            } else {
                match_hub_label(&loc_l).unwrap_or("Hub")
            };
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Hub,
                label: label.to_string(),
            });
        }
    }

    // 4. GOLD-STANDARD SIGNAL #3: Active Mission start & Mission name
    //    `Game [Info]: OnStateStarted, mission type=MT_RESCUE` (never fires on Hubs)
    if let Some(idx) = line.find("OnStateStarted, mission type=") {
        let mtype = line[idx + "OnStateStarted, mission type=".len()..].trim();
        if !mtype.is_empty() && !mtype.eq_ignore_ascii_case("MT_PVP") {
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Mission,
                label: "Mission".to_string(),
            });
        }
    }

    //    `Script [Info]: MissionIntro.lua: MissionName: METIS`
    if let Some(idx) = line.find("MissionIntro.lua: MissionName:") {
        let raw_name = line[idx + "MissionIntro.lua: MissionName:".len()..].trim();
        if !raw_name.is_empty() {
            let pretty = title_case_mission(raw_name);
            return Some(EeLogEvent::Location {
                kind: GameLocationKind::Mission,
                label: format!("Mission ({pretty})"),
            });
        }
    }

    //    Seamless Hub -> Mission door/elevator (`EidolonMP.lua: Host entering plains with MissionInfo:`)
    if line.contains("EidolonMP.lua: Host entering plains") {
        return Some(EeLogEvent::Location {
            kind: GameLocationKind::Mission,
            label: "Mission".to_string(),
        });
    }

    // 5. GOLD-STANDARD SIGNAL #4: `ThemedSquadOverlay.lua: Current UI mode: <N>`
    //    1 = Orbiter/FrontEnd, 2 = Hub Town, 4 = Active Mission
    if let Some(idx) = line.find("ThemedSquadOverlay.lua: Current UI mode:") {
        let mode = line[idx + "ThemedSquadOverlay.lua: Current UI mode:".len()..].trim();
        match mode {
            "1" => {
                return Some(EeLogEvent::Location {
                    kind: GameLocationKind::Hub,
                    label: "Orbiter".to_string(),
                });
            }
            "4" => {
                return Some(EeLogEvent::Location {
                    kind: GameLocationKind::Mission,
                    label: "Mission".to_string(),
                });
            }
            // Note: mode "2" is Hub, already labeled more specifically by `Init town game rules` / `HMSG_JOIN`
            _ => {}
        }
    }

    // 6. Primary Level Open / Connected lines (filtered against background/portrait/loading regions!)
    for marker in [
        "ServerFramework:OpenLevel - ",
        "===[ Game successfully connected to: ",
        "Sys [Info]: LoadLevel ",
    ] {
        if let Some(idx) = line.find(marker) {
            let path = line[idx + marker.len()..]
                .split(" ]===")
                .next()
                .unwrap_or("")
                .trim();
            let path_l = path.to_ascii_lowercase();
            if path_l.is_empty() || is_non_gameplay_region(&path_l) {
                return None;
            }
            if let Some(hub) = match_hub_label(&path_l) {
                return Some(EeLogEvent::Location {
                    kind: GameLocationKind::Hub,
                    label: hub.to_string(),
                });
            }
            if path_l.contains("/lotus/levels/proc/")
                || path_l.contains("/lotus/levels/railjack/")
                || path_l.contains("/lotus/levels/duviri/")
                || path_l.contains("eidolonplains")
                || path_l.contains("orbvallis")
                || path_l.contains("cambiondrift")
                || path_l.contains("/landscape/")
            {
                return Some(EeLogEvent::Location {
                    kind: GameLocationKind::Mission,
                    label: "Mission".to_string(),
                });
            }
        }
    }

    None
}

/// Applies a parsed location update without letting a generic label (`"Hub"` or `"Mission"`)
/// overwrite a more specific label of the SAME kind (`"Sanctum Anatomica"` or `"Mission (Metis)"`).
pub fn merge_location_update(
    cur_kind: &GameLocationKind,
    cur_label: &str,
    new_kind: GameLocationKind,
    new_label: String,
) -> Option<(GameLocationKind, String)> {
    if *cur_kind == new_kind {
        let is_downgrade_to_generic = (new_kind == GameLocationKind::Hub
            && new_label == "Hub"
            && cur_label != "Hub")
            || (new_kind == GameLocationKind::Mission
                && new_label == "Mission"
                && cur_label.starts_with("Mission ("));
        if is_downgrade_to_generic || cur_label == new_label {
            return None;
        }
    }
    Some((new_kind, new_label))
}


