use awakened_warframe_trade_lib::db::AppSettings;
use awakened_warframe_trade_lib::ee_log::{
    compute_desired_wfm_status, drain_complete_lines, line_might_be_relevant,
    merge_location_update, parse_ee_log_line, parse_trade_item_line, EeLogEvent, GameLocationKind,
    GamePresenceState, TradeLogParser,
};
use awakened_warframe_trade_lib::market::WfmStatus;

fn replay(lines: &[&str]) -> (GameLocationKind, String) {
    let mut kind = GameLocationKind::Unknown;
    let mut label = String::new();
    for line in lines {
        if let Some(EeLogEvent::Location {
            kind: nk,
            label: nl,
        }) = parse_ee_log_line(line)
        {
            if let Some((k, l)) = merge_location_update(&kind, &label, nk, nl) {
                kind = k;
                label = l;
            }
        }
    }
    (kind, label)
}

#[test]
fn replays_real_2026_ee_log_session_without_false_positives() {
    let (k, l) = replay(&[
        "6.305 Game [Info]: ServerFramework:OpenLevel - /Lotus/Levels/Proc/PlayerShip/AeAy.lp",
        "10.475 Sys [Info]: Loading game rules: AlternateLotusFrontEndGameRules",
        "13.088 Sys [Info]: ===[ Game successfully connected to: /Lotus/Levels/Proc/PlayerShip/AeAy.lp ]===",
        "16.939 Script [Info]: Hub.lua: Initializing UI triggers",
        "22.991 Sys [Info]: Starting new background region: /Lotus/Levels/Hub/SolarMap.level",
        "22.992 Sys [Info]: RegionMgrImpl::SetLevel /Lotus/Levels/Hub/SolarMap.level",
        "126.678 Script [Info]: MapRedux.lua: Location: \tMercuryHUB",
        "128.191 Script [Info]: MapRedux.lua: MapRedux::NodeRollOver DeimosHub - NECRALISK",
    ]);
    assert_eq!(k, GameLocationKind::Hub);
    assert_eq!(l, "Orbiter");

    let (k, l) = replay(&[
        "32.146 Game [Info]: ServerFramework:OpenLevel - /Lotus/Levels/Proc/Corpus/CorpusGasCityRescue/EgIW.lp",
        "33.363 Sys [Info]: Starting new background region: /Lotus/Levels/Episodes/LisetInFlightAtmosphere.level",
        "35.426 Sys [Info]: Loading game rules: LotusGameRules",
        "36.738 Game [Info]: OnStateStarted, mission type=MT_RESCUE",
        "36.747 Script [Info]: ThemedSquadOverlay.lua: Current UI mode: 4",
        "36.758 Script [Info]: MissionIntro.lua: MissionName: METIS",
        "48.072 Sys [Info]: Starting new background region: /Lotus/Levels/Lore/TeshinPostNewWarPortrait.level",
        "48.073 Sys [Info]: RegionMgrImpl::SetLevel /Lotus/Levels/Lore/TeshinPostNewWarPortrait.level",
    ]);
    assert_eq!(k, GameLocationKind::Mission);
    assert_eq!(l, "Mission (Metis)");

    let (k, l) = replay(&[
        "79.923 Game [Info]: ServerFramework:OpenLevel - /Lotus/Levels/Proc/TauPrequel/EntratiLabHubTauPrequel/KUKM.lp",
        "83.143 Sys [Info]: Loading game rules: LotusHubGameRulesTown",
        "83.322 Game [Info]: Init town game rules - hub level name: EntratiLabHub_HUB",
        "85.142 Script [Info]: ThemedSquadOverlay.lua: Current UI mode: 2",
        "85.457 Sys [Info]: LotusHub HMSG_JOIN: channel=ALTDEIMOSHUB_EU_EN_0, hubIndex=0, localId=1498, location=AltDeimosHub",
    ]);
    assert_eq!(k, GameLocationKind::Hub);
    assert_eq!(l, "Sanctum Anatomica");

    let (k, l) = replay(&[
        "99.177 Sys [Info]: Loading game rules: LotusGameRules",
        "99.180 Script [Info]: EidolonMP.lua: Host entering plains with MissionInfo: ",
        "99.252 Game [Info]: SetReturnToLobbyLevelArgs: /Lotus/Levels/Proc/TauPrequel/EntratiLabHubTauPrequel/KUKM.lp",
        "99.252 Game [Info]: Hub level name: EntratiLabHub_HUB",
        "99.271 Game [Info]: OnStateStarted, mission type=MT_VAULTS",
        "99.295 Game [Info]: SetReturnToLobbyLevelArgs: /Lotus/Levels/Proc/TauPrequel/EntratiLabHubTauPrequel",
        "99.295 Game [Info]: Hub level name: EntratiLabHub_HUB",
    ]);
    assert_eq!(k, GameLocationKind::Mission);
    assert_eq!(l, "Mission");

    let (k, l) = replay(&[
        "152.021 Game [Info]: ServerFramework:OpenLevel - /Lotus/Levels/Proc/Zariman/ZarimanHub/CgjpwAA.lp",
        "152.070 Sys [Info]: Lobby: 0",
        "154.540 Sys [Info]: Loading game rules: LotusHubGameRulesTown",
        "154.779 Game [Info]: Init town game rules - hub level name: ZarimanHub_HUB",
    ]);
    assert_eq!(k, GameLocationKind::Hub);
    assert_eq!(l, "Chrysalith");
}

#[test]
fn parses_ingame_whisper_tab_and_strips_platform_glyphs() {
    assert_eq!(
        parse_ee_log_line(
            "914.762 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: FLoid to index 4"
        ),
        Some(EeLogEvent::Whisper {
            sender: "Loid".into(),
            message: None,
        })
    );
    assert_eq!(
        parse_ee_log_line(
            "928.113 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: Fpsychoantisocialcatminus to index 5"
        ),
        Some(EeLogEvent::Whisper {
            sender: "psychoantisocialcatminus".into(),
            message: None,
        })
    );
    assert_eq!(
        parse_ee_log_line(
            "234.567 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: FBuyerTenno\u{E000} to index 4"
        ),
        Some(EeLogEvent::Whisper {
            sender: "BuyerTenno".into(),
            message: None,
        })
    );

    for ignored in [
        "914.763 Script [Info]: ChatRedux.lua: Chat: Filters for FLoid:",
        "919.884 Net [Info]: 921.787 Net [Info]: 926.297 Net [Info]: IRC out: PRIVMSG Loid :123",
        "17.638 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: C5b2f2f60be87e484e5731bd3 to index 1",
        "17.639 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: A68df255dfcfa54ad1105627d to index 2",
        "17.639 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: T_EN_EU to index 3",
        "23.137 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: S6b0f102594754845d10f46f5 to index 1",
        "84.040 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with channel name: H_ALTDEIMOSHUB_EU_EN_0 to index 2",
    ] {
        assert_eq!(parse_ee_log_line(ignored), None);
    }
}

#[test]
fn streaming_chunk_drainer_stitches_split_dm_line() {
    let mut pending = Vec::new();
    let mut events = Vec::new();

    let part1 = b"928.113 Script [Info]: ChatRedux.lua: ChatRedux::AddTab: Adding tab with ";
    let part2 = b"channel name: Fpsychoantisocialcatminus to index 5\r\n928.114 Sys [Info]: texture\r\n";

    for chunk in [&part1[..], &part2[..]] {
        drain_complete_lines(&mut pending, chunk, |raw| {
            if line_might_be_relevant(raw) {
                let s = String::from_utf8_lossy(raw);
                if let Some(ev) = parse_ee_log_line(&s) {
                    events.push(ev);
                }
            }
        });
    }

    assert!(pending.is_empty());
    assert_eq!(
        events,
        vec![EeLogEvent::Whisper {
            sender: "psychoantisocialcatminus".into(),
            message: None,
        }]
    );
}

#[test]
fn parses_real_2026_multiline_trade_dialog_and_strips_pua_glyphs() {
    let mut parser = TradeLogParser::default();
    let log_lines = [
        "10901.063 Sys [Info]: Created /Lotus/Interface/Dialog.swf",
        "10901.063 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:",
        "Akarius Prime Link",
        "",
        "and will receive from psychoantisocialcatminus\u{E000} the following:",
        "Arcane Concentration \u{E10A}\u{E10A}\u{E10A}\u{E10A}\u{E10A}",
        "Arcane Deflection \u{E10A}\u{E10A}\u{E10A}\u{E10A}\u{E10A}",
        "Arcane Impetus \u{E10A}\u{E10A}\u{E10A}\u{E10A}\u{E10A}, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)",
        "10904.284 Script [Info]: Dialog.lua: SendResult_MENU_SELECT()",
        "10904.284 Script [Info]: Dialog.lua: Dialog::SendResult(4)",
        "10905.139 Sys [Info]: Created /Lotus/Interface/Dialog.swf",
        "10905.139 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, title= leftItem=/Menu/Confirm_Item_Ok)",
    ];

    let mut confirmed = None;
    for line in log_lines {
        let raw = line.as_bytes();
        if parser.is_collecting() || line_might_be_relevant(raw) {
            if let Some(t) = parser.feed_line(line) {
                confirmed = Some(t);
            }
        }
    }

    let trade = confirmed.expect("trade should confirm on CreateOk success dialog");
    assert_eq!(trade.counterpart, "psychoantisocialcatminus");
    assert_eq!(trade.offered.len(), 1);
    assert_eq!(trade.offered[0].name, "Akarius Prime Link");
    assert_eq!(trade.offered[0].quantity, 1);

    assert_eq!(trade.received.len(), 3);
    assert_eq!(trade.received[0].name, "Arcane Concentration");
    assert_eq!(trade.received[1].name, "Arcane Deflection");
    assert_eq!(trade.received[2].name, "Arcane Impetus");
}

#[test]
fn parses_platinum_mod_rank_relic_and_ignores_cancelled_trade() {
    let mut parser = TradeLogParser::default();

    for line in [
        "100.0 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:",
        "Serration (Rank 10)",
        "",
        "and will receive from BuyerTenno the following:",
        "Platinum x 120, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)",
        "104.0 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was cancelled., title= leftItem=/Menu/Confirm_Item_Ok)",
        "105.0 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, title= leftItem=/Menu/Confirm_Item_Ok)",
    ] {
        assert!(parser.feed_line(line).is_none());
    }

    let mut confirmed = None;
    for line in [
        "200.0 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:",
        "Bite (Rank 10)",
        "Lith C11 Relic [Radiant]",
        "Lith C11 Relic [Radiant]",
        "",
        "and will receive from RichTenno\u{E001} the following:",
        "Platinum x 1,250, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)",
        "204.0 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, title= leftItem=/Menu/Confirm_Item_Ok)",
    ] {
        if let Some(t) = parser.feed_line(line) {
            confirmed = Some(t);
        }
    }

    let trade = confirmed.expect("confirmed trade expected");
    assert_eq!(trade.counterpart, "RichTenno");
    assert_eq!(trade.offered.len(), 2);
    assert_eq!(trade.offered[0].name, "Bite");
    assert_eq!(trade.offered[0].rank, Some(10));
    assert_eq!(trade.offered[1].name, "Lith C11 Relic");
    assert_eq!(trade.offered[1].subtype.as_deref(), Some("radiant"));
    assert_eq!(trade.offered[1].quantity, 2);
    assert_eq!(trade.received.len(), 1);
    assert!(trade.received[0].is_platinum);
    assert_eq!(trade.received[0].quantity, 1250);

    let mut primed_confirmed = None;
    for line in [
        "24701.650 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:",
        "Primed Firestorm (LEGENDARY RANK 10)",
        "",
        "and will receive from ruri233 the following:",
        "Platinum x 100, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)",
        "24708.336 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, title= leftItem=/Menu/Confirm_Item_Ok)",
    ] {
        if let Some(t) = parser.feed_line(line) {
            primed_confirmed = Some(t);
        }
    }
    let pt = primed_confirmed.expect("should emit confirmed Primed Firestorm trade");
    assert_eq!(pt.counterpart, "ruri233");
    assert_eq!(pt.offered.len(), 1);
    assert_eq!(pt.offered[0].name, "Primed Firestorm");
    assert_eq!(pt.offered[0].rank, Some(10));
    assert_eq!(pt.offered[0].quantity, 1);
    assert_eq!(pt.received.len(), 1);
    assert!(pt.received[0].is_platinum);
    assert_eq!(pt.received[0].quantity, 100);

    let unranked = parse_trade_item_line("Primed Continuity (LEGENDARY UNRANKED)")
        .expect("should parse unranked legendary mod");
    assert_eq!(unranked.name, "Primed Continuity");
    assert_eq!(unranked.rank, Some(0));
}

#[test]
fn parses_real_2026_relic_reward_log_events() {
    assert_eq!(
        parse_ee_log_line(
            "6716.408 Sys [Info]: VoidProjections: 57d6c0263ade7f9e54918834 gets reward /Lotus/StoreItems/Types/Recipes/Weapons/WeaponParts/KestrelPrimeBlade"
        ),
        Some(EeLogEvent::RelicOwnReward {
            item_name: "Kestrel Prime Blade".into(),
        })
    );
    assert_eq!(
        parse_ee_log_line(
            "7248.655 Sys [Info]: VoidProjections: 57d6c0263ade7f9e54918834 gets reward /Lotus/StoreItems/Types/Recipes/Weapons/WeaponParts/DualZorenPrimeBlade"
        ),
        Some(EeLogEvent::RelicOwnReward {
            item_name: "Dual Zoren Prime Blade".into(),
        })
    );
    assert_eq!(
        parse_ee_log_line(
            "7762.827 Sys [Info]: VoidProjections: 57d6c0263ade7f9e54918834 gets reward /Lotus/StoreItems/Types/Recipes/Weapons/BratonPrimeBlueprint"
        ),
        Some(EeLogEvent::RelicOwnReward {
            item_name: "Braton Prime Blueprint".into(),
        })
    );
    assert_eq!(
        parse_ee_log_line("7248.906 Script [Info]: ProjectionRewardChoice.lua: Got rewards"),
        Some(EeLogEvent::RelicRewardsReady)
    );
    assert_eq!(
        parse_ee_log_line(
            "7263.906 Script [Info]: ProjectionRewardChoice.lua: Relic reward screen shut down"
        ),
        Some(EeLogEvent::RelicRewardsClosed)
    );
}

#[test]
fn computes_wfm_status_priority_for_dnd_afk_and_adaptive() {
    let mut settings = AppSettings::default();
    let mut presence = GamePresenceState::default();
    presence.state = GameLocationKind::Hub;

    assert_eq!(compute_desired_wfm_status(&settings, &presence), None);

    settings.adaptive_wfm_status = true;
    assert_eq!(
        compute_desired_wfm_status(&settings, &presence),
        Some(WfmStatus::InGame)
    );
    presence.state = GameLocationKind::Mission;
    assert_eq!(
        compute_desired_wfm_status(&settings, &presence),
        Some(WfmStatus::Invisible)
    );

    presence.state = GameLocationKind::Hub;
    settings.afk_check_enabled = true;
    presence.is_afk = true;
    assert_eq!(
        compute_desired_wfm_status(&settings, &presence),
        Some(WfmStatus::Invisible)
    );

    presence.is_afk = false;
    settings.adaptive_wfm_status = false;
    settings.afk_check_enabled = false;
    settings.dnd_mode = true;
    assert_eq!(
        compute_desired_wfm_status(&settings, &presence),
        Some(WfmStatus::Invisible)
    );
}
