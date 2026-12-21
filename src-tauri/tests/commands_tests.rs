use std::collections::HashMap;
use std::path::PathBuf;

use awakened_warframe_trade_lib::commands::{
    compute_bulk_update_price, compute_sma_price, is_void_fissure_rewards_header,
    run_relic_ocr_on_frame,
};
use awakened_warframe_trade_lib::db::ItemCache;
use awakened_warframe_trade_lib::market::{
    AuthSession, AuthUser, ItemI18n, ItemSalesSummary, MarketItem, MarketOrder, OrderUser,
    TopOrders,
};
use awakened_warframe_trade_lib::ocr::{self, OcrConfig, PaddleOcrManager};
use awakened_warframe_trade_lib::platform;

fn mk_order(
    id: &str,
    order_type: &str,
    platinum: u32,
    rank: Option<u32>,
    subtype: Option<&str>,
    user: &str,
) -> MarketOrder {
    MarketOrder {
        id: id.into(),
        item_id: Some("item1".into()),
        order_type: order_type.into(),
        platinum,
        quantity: 1,
        rank,
        per_trade: None,
        subtype: subtype.map(|s| s.into()),
        visible: Some(true),
        created_at: None,
        updated_at: None,
        user: Some(OrderUser {
            id: None,
            ingame_name: user.into(),
            slug: None,
            status: Some("ingame".into()),
            reputation: None,
            platform: None,
            crossplay: None,
            last_seen: None,
        }),
        item: None,
    }
}

#[test]
fn bulk_update_matches_undercut_or_bumps_at_same_price() {
    let my_sell = mk_order("mine", "sell", 50, Some(10), None, "Clarn");
    let competitors = TopOrders {
        sell: vec![
            mk_order("r0", "sell", 10, Some(0), None, "LowRankSeller"),
            mk_order("mine", "sell", 30, Some(10), None, "Clarn"),
            mk_order("c1", "sell", 44, Some(10), None, "OtherTenno"),
            mk_order("c2", "sell", 55, Some(10), None, "HigherSeller"),
        ],
        buy: vec![],
    };

    assert_eq!(
        compute_bulk_update_price(&my_sell, Some(&competitors), Some("Clarn"), false),
        (50, false)
    );
    assert_eq!(
        compute_bulk_update_price(&my_sell, Some(&competitors), Some("Clarn"), true),
        (44, true)
    );

    let my_cheaper_sell = mk_order("mine", "sell", 40, Some(10), None, "Clarn");
    assert_eq!(
        compute_bulk_update_price(&my_cheaper_sell, Some(&competitors), Some("Clarn"), true),
        (40, false)
    );
    // When raise_to_next_lowest is enabled, sole lowest seller at 40p raises to next lowest (44p)
    assert_eq!(
        awakened_warframe_trade_lib::commands::compute_bulk_update_price_ex(
            &my_cheaper_sell,
            Some(&competitors),
            Some("Clarn"),
            true,
            true
        ),
        (44, true)
    );

    let my_buy = mk_order("my_buy", "buy", 55, None, Some("radiant"), "Clarn");
    let buy_comps = TopOrders {
        sell: vec![],
        buy: vec![
            mk_order("b0", "buy", 99, None, Some("intact"), "WrongSubtype"),
            mk_order("b1", "buy", 62, None, Some("radiant"), "HigherBuyer"),
        ],
    };
    assert_eq!(
        compute_bulk_update_price(&my_buy, Some(&buy_comps), Some("Clarn"), true),
        (62, true)
    );
}

#[test]
fn compute_sma_price_applies_offset_and_clamps_to_minimum_one() {
    let sales = ItemSalesSummary {
        sold_today: 12,
        sold_week: 50,
        sold_month: 200,
        avg_price_24h: Some(45.0),
        moving_avg: Some(42.6),
        avg_price_period: Some("24h".into()),
        mod_rank: None,
    };
    assert_eq!(compute_sma_price(Some(&sales), 0), Some((43, 42.6)));
    assert_eq!(compute_sma_price(Some(&sales), 5), Some((48, 42.6)));
    assert_eq!(compute_sma_price(Some(&sales), -3), Some((40, 42.6)));
    assert_eq!(compute_sma_price(Some(&sales), -100), Some((1, 42.6)));

    let fallback_sales = ItemSalesSummary {
        moving_avg: None,
        ..sales.clone()
    };
    assert_eq!(compute_sma_price(Some(&fallback_sales), -2), Some((43, 45.0)));

    // Perfect Number pretty SMA rounding: 31,32 -> 30; 33,34 -> 35; 36,37 -> 35; 38,39 -> 40
    use awakened_warframe_trade_lib::commands::{
        compute_sma_price_with_rounding, round_to_perfect_number,
    };
    assert_eq!(round_to_perfect_number(31), 30);
    assert_eq!(round_to_perfect_number(32), 30);
    assert_eq!(round_to_perfect_number(33), 35);
    assert_eq!(round_to_perfect_number(34), 35);
    assert_eq!(round_to_perfect_number(36), 35);
    assert_eq!(round_to_perfect_number(38), 40);
    assert_eq!(round_to_perfect_number(3), 3);
    assert_eq!(
        compute_sma_price_with_rounding(Some(&sales), 0, true),
        Some((45, 42.6))
    );
}

#[test]
fn matches_all_real_relic_reward_screenshots() {
    let dir = PathBuf::from(
        r"C:\Users\claus.CLARNCPC\.gemini\antigravity\brain\94e9d8e2-63cf-43fd-9af9-2a607ca633bf\.user_uploaded",
    );
    if !dir.exists() {
        return;
    }

    let tmp_db = std::env::temp_dir().join("awt_relic_ocr_test_ext.db");
    let _ = std::fs::remove_file(&tmp_db);
    let cache = ItemCache::open(&tmp_db).expect("open temp cache");
    let names = [
        "Bronco Prime Barrel",
        "Daikyu Prime Upper Limb",
        "Orthos Prime Handle",
        "Trumna Prime Blueprint",
        "Zylok Prime Barrel",
        "Vadarya Prime Receiver",
        "Perigale Prime Blueprint",
        "Perigale Prime Receiver",
        "Caliban Prime Blueprint",
        "Braton Prime Stock",
        "Daikyu Prime Blueprint",
        "Corufell Prime Stock",
        "Alternox Prime Barrel",
        "Lavos Prime Chassis Blueprint",
        "Lavos Prime Neuroptics Blueprint",
        "Lavos Prime Systems Blueprint",
        "Lavos Prime Blueprint",
        "Lavos Prime Set",
    ];
    let items: Vec<MarketItem> = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut i18n = HashMap::new();
            i18n.insert(
                "en".to_string(),
                ItemI18n {
                    name: (*n).to_string(),
                    thumb: None,
                    icon: None,
                    description: None,
                },
            );
            MarketItem {
                id: format!("id-{i}"),
                slug: n.to_lowercase().replace(' ', "_"),
                game_ref: None,
                tags: vec!["prime".into()],
                ducats: Some(45),
                max_rank: None,
                vaulted: Some(false),
                trading_tax: Some(2000),
                i18n,
            }
        })
        .collect();
    cache.upsert_items(&items, "en").expect("upsert");

    let paddle_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("com.awakenedwarframetrade.app").join("paddle_models"))
        .unwrap_or_else(|| std::env::temp_dir().join("awt_no_paddle"));
    let paddle = PaddleOcrManager::new(paddle_dir);
    let ocr_cfg = OcrConfig::warframe_default(None, false);

    let cases: &[(&str, &[&str])] = &[
        (
            "media_1796212087833_5fdb6c32.jpg",
            &[
                "Forma Blueprint",
                "Bronco Prime Barrel",
                "Daikyu Prime Upper Limb",
                "Orthos Prime Handle",
            ],
        ),
        (
            "media_1796212827730_d110bb3a.jpg",
            &[
                "Trumna Prime Blueprint",
                "Zylok Prime Barrel",
                "Vadarya Prime Receiver",
                "Perigale Prime Blueprint",
            ],
        ),
        (
            "media_1796213439966_da216794.jpg",
            &[
                "Trumna Prime Blueprint",
                "Perigale Prime Receiver",
                "Caliban Prime Blueprint",
            ],
        ),
        (
            "media_1796213591499_c5703028.jpg",
            &["Braton Prime Stock", "Caliban Prime Blueprint"],
        ),
    ];

    if paddle.models_installed() {
        for &(fname, expected) in cases {
            let path = dir.join(fname);
            if !path.exists() {
                continue;
            }
            let img = image::open(&path).expect("open jpg").to_rgba8();
            let (w, h) = img.dimensions();
            let frame = platform::CapturedFrame {
                screen_x: 0,
                screen_y: 0,
                width: w,
                height: h,
                cursor_x: w as f64 / 2.0,
                cursor_y: h as f64 / 2.0,
                rgba: img.into_raw(),
            };

            let matched =
                run_relic_ocr_on_frame(&frame, &cache, &paddle, &ocr_cfg, None).expect("ocr");
            let got: Vec<String> = matched.iter().map(|m| m.name.clone()).collect();
            assert_eq!(got.len(), expected.len(), "Mismatch on {fname}: got={got:?}");
            for (g, e) in got.iter().zip(expected.iter()) {
                assert_eq!(g, e, "Wrong item on {fname}: got={got:?}");
            }
        }
    }

    let synthetic_lines = vec![
        platform::OcrLine {
            text: "Corufell Prime Stock Alternox Prime Barrel".into(),
            distance_px: 0.0,
            min_x: 200.0,
            max_x: 520.0,
            min_y: 200.0,
            max_y: 218.0,
            center_x: 360.0,
            center_y: 209.0,
        },
        platform::OcrLine {
            text: "Lavos Prime Chassis".into(),
            distance_px: 0.0,
            min_x: 560.0,
            max_x: 690.0,
            min_y: 196.0,
            max_y: 212.0,
            center_x: 625.0,
            center_y: 204.0,
        },
        platform::OcrLine {
            text: "Blueprint".into(),
            distance_px: 0.0,
            min_x: 590.0,
            max_x: 660.0,
            min_y: 214.0,
            max_y: 228.0,
            center_x: 625.0,
            center_y: 221.0,
        },
    ];
    let matched = cache
        .match_relic_reward_ocr_lines(&synthetic_lines, 1075.0, Some("Prime Daikyu Blueprint"))
        .expect("match synthetic");
    let got: Vec<String> = matched.iter().map(|m| m.name.clone()).collect();
    assert_eq!(
        got,
        vec![
            "Daikyu Prime Blueprint",
            "Corufell Prime Stock",
            "Alternox Prime Barrel",
            "Lavos Prime Chassis Blueprint",
        ]
    );

    let dup_jitter_lines = vec![
        platform::OcrLine {
            text: "Caliban Prime Blueprint".into(),
            distance_px: 0.0,
            min_x: 240.0,
            max_x: 410.0,
            min_y: 120.0,
            max_y: 138.0,
            center_x: 325.0,
            center_y: 129.0,
        },
        platform::OcrLine {
            text: "Trumna Prime Blueprint".into(),
            distance_px: 0.0,
            min_x: 480.0,
            max_x: 640.0,
            min_y: 120.0,
            max_y: 138.0,
            center_x: 560.0,
            center_y: 129.0,
        },
        platform::OcrLine {
            text: "Trumna Prime Blueprint".into(),
            distance_px: 0.0,
            min_x: 555.0,
            max_x: 715.0,
            min_y: 120.0,
            max_y: 138.0,
            center_x: 635.0,
            center_y: 129.0,
        },
        platform::OcrLine {
            text: "Trumna Prime Blueprint".into(),
            distance_px: 0.0,
            min_x: 745.0,
            max_x: 905.0,
            min_y: 120.0,
            max_y: 138.0,
            center_x: 825.0,
            center_y: 129.0,
        },
    ];
    let deduped = cache
        .match_relic_reward_ocr_lines(&dup_jitter_lines, 1100.0, None)
        .expect("match dedup");
    let got_dedup: Vec<String> = deduped.iter().map(|m| m.name.clone()).collect();
    assert_eq!(
        got_dedup,
        vec![
            "Caliban Prime Blueprint",
            "Trumna Prime Blueprint",
            "Trumna Prime Blueprint",
        ]
    );

    assert!(is_void_fissure_rewards_header("VOID FISSURE / REWARDS"));
    assert!(is_void_fissure_rewards_header("VOID FISSUREIREWARDS"));
    assert!(!is_void_fissure_rewards_header("EXCALIBUR UMBRA"));

    // Regression: Primed Mods (e.g. "Primed Polar Magazine") must NEVER enter the Relic Reward
    // catalog, and internal Lotus codenames from EE.log (e.g. `PrimePolearmHandle` ->
    // "Prime Polearm Handle" for Orthos Prime Handle) must NEVER fuzzy-inject a phantom 4th card!
    let primed_mods = vec![
        MarketItem {
            id: "mod-primed-polar-mag".into(),
            slug: "primed_polar_magazine".into(),
            game_ref: None,
            tags: vec!["mod".into(), "archgun".into()],
            ducats: None,
            max_rank: Some(10),
            vaulted: None,
            trading_tax: Some(1_000_000),
            i18n: HashMap::from([(
                "en".to_string(),
                ItemI18n {
                    name: "Primed Polar Magazine".into(),
                    thumb: None,
                    icon: None,
                    description: None,
                },
            )]),
        },
        MarketItem {
            id: "mod-primed-flow".into(),
            slug: "primed_flow".into(),
            game_ref: None,
            tags: vec!["mod".into(), "warframe".into()],
            ducats: None,
            max_rank: Some(10),
            vaulted: None,
            trading_tax: Some(1_000_000),
            i18n: HashMap::from([(
                "en".to_string(),
                ItemI18n {
                    name: "Primed Flow".into(),
                    thumb: None,
                    icon: None,
                    description: None,
                },
            )]),
        },
    ];
    cache.upsert_items(&primed_mods, "en").expect("upsert primed mods");

    let three_card_lines = vec![
        platform::OcrLine {
            text: "Orthos Prime Handle".into(),
            distance_px: 0.0,
            min_x: 190.0,
            max_x: 340.0,
            min_y: 80.0,
            max_y: 96.0,
            center_x: 265.0,
            center_y: 88.0,
        },
        platform::OcrLine {
            text: "Orthos Prime Handle".into(),
            distance_px: 0.0,
            min_x: 420.0,
            max_x: 570.0,
            min_y: 80.0,
            max_y: 96.0,
            center_x: 495.0,
            center_y: 88.0,
        },
        platform::OcrLine {
            text: "Bronco Prime Barrel".into(),
            distance_px: 0.0,
            min_x: 650.0,
            max_x: 800.0,
            min_y: 80.0,
            max_y: 96.0,
            center_x: 725.0,
            center_y: 88.0,
        },
        platform::OcrLine {
            text: "cuteEness".into(),
            distance_px: 0.0,
            min_x: 455.0,
            max_x: 535.0,
            min_y: 135.0,
            max_y: 150.0,
            center_x: 495.0,
            center_y: 142.0,
        },
        platform::OcrLine {
            text: "palorand375".into(),
            distance_px: 0.0,
            min_x: 680.0,
            max_x: 770.0,
            min_y: 135.0,
            max_y: 150.0,
            center_x: 725.0,
            center_y: 142.0,
        },
        platform::OcrLine {
            text: "Zachary".into(),
            distance_px: 0.0,
            min_x: 695.0,
            max_x: 755.0,
            min_y: 155.0,
            max_y: 170.0,
            center_x: 725.0,
            center_y: 162.0,
        },
    ];
    let matched_3 = cache
        .match_relic_reward_ocr_lines(&three_card_lines, 1000.0, Some("Prime Polearm Handle"))
        .expect("match 3 cards with Lotus codename hint");
    let got_3: Vec<String> = matched_3.iter().map(|m| m.name.clone()).collect();
    assert_eq!(
        got_3,
        vec![
            "Orthos Prime Handle",
            "Orthos Prime Handle",
            "Bronco Prime Barrel",
        ]
    );

    // Also verify on the actual uploaded 3-card screenshot (cropped to Warframe's exact relic band)
    let real_3_path = dir.join("media_1796321255208_963d034d.jpg");
    if paddle.models_installed() && real_3_path.exists() {
        let full = image::open(&real_3_path).expect("open 3-card jpg").to_rgba8();
        let (fw, fh) = full.dimensions();
        let rx = ((fw as f64) * 0.24).round() as u32;
        let ry = ((fh as f64) * 0.34).round() as u32;
        let cw = (((fw as f64) * 0.52).round() as u32).min(fw.saturating_sub(rx));
        let ch = (((fh as f64) * 0.18).round() as u32).min(fh.saturating_sub(ry));
        let crop = image::imageops::crop_imm(&full, rx, ry, cw, ch).to_image();
        let frame = platform::CapturedFrame {
            screen_x: rx as i32,
            screen_y: ry as i32,
            width: cw,
            height: ch,
            cursor_x: cw as f64 / 2.0,
            cursor_y: ch as f64 / 2.0,
            rgba: crop.into_raw(),
        };
        let real_matched = run_relic_ocr_on_frame(
            &frame,
            &cache,
            &paddle,
            &ocr_cfg,
            Some("Prime Polearm Handle"),
        )
        .expect("ocr on real 3-card screenshot");
        let real_got: Vec<String> = real_matched.iter().map(|m| m.name.clone()).collect();
        assert_eq!(
            real_got,
            vec![
                "Orthos Prime Handle",
                "Orthos Prime Handle",
                "Bronco Prime Barrel",
            ]
        );
    }

    let _ = std::fs::remove_file(&tmp_db);
}

#[test]
fn finds_related_component_items_and_matches_real_inventory_tooltips() {
    let tmp_db = std::env::temp_dir().join("awt_test_inventory_tooltips_ext.db");
    let _ = std::fs::remove_file(&tmp_db);
    let cache = ItemCache::open(&tmp_db).expect("open tmp db");

    let names = [
        "Equinox Prime Set",
        "Equinox Prime Blueprint",
        "Equinox Prime Chassis Blueprint",
        "Equinox Prime Neuroptics Blueprint",
        "Equinox Prime Systems Blueprint",
        "Akarius Prime Set",
        "Akarius Prime Blueprint",
        "Akarius Prime Barrel",
        "Akarius Prime Receiver",
        "Akarius Prime Link",
        "Gara Prime Set",
        "Gara Prime Blueprint",
        "Gara Prime Chassis Blueprint",
        "Gara Prime Neuroptics Blueprint",
        "Gara Prime Systems Blueprint",
        "Wisp Prime Set",
        "Wisp Prime Blueprint",
        "Wisp Prime Chassis Blueprint",
        "Wisp Prime Neuroptics Blueprint",
        "Wisp Prime Systems Blueprint",
        "Fang Prime Set",
        "Fang Prime Blueprint",
        "Fang Prime Blade",
        "Fang Prime Handle",
        "Astilla Prime Set",
        "Astilla Prime Blueprint",
        "Astilla Prime Barrel",
        "Astilla Prime Receiver",
        "Astilla Prime Stock",
        "Braton Vandal Set",
        "Braton Vandal Blueprint",
        "Braton Vandal Barrel",
        "Braton Vandal Receiver",
        "Braton Vandal Stock",
        "Braton Prime Set",
        "Braton Prime Blueprint",
        "Braton Prime Barrel",
        "Braton Prime Receiver",
        "Braton Prime Stock",
        "Boar Prime Blueprint",
        "Quassus Prime Blueprint",
        "Aklex Prime Set",
        "Aklex Prime Blueprint",
        "Aklex Prime Link",
        "Corvas Prime Set",
        "Corvas Prime Receiver",
        "Nezha Prime Set",
        "Nezha Prime Blueprint",
        "Nezha Prime Systems Blueprint",
        "Zhuge Prime Blueprint",
        "Venka Prime Blueprint",
        "Shade Prime Blueprint",
        "Khora Prime Blueprint",
        "Limbo Prime Blueprint",
        "Hildryn Prime Set",
        "Phantasma Prime Blueprint",
        "Forma Blueprint",
        "Serration",
    ];

    let items: Vec<MarketItem> = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut i18n = HashMap::new();
            i18n.insert(
                "en".to_string(),
                ItemI18n {
                    name: (*n).to_string(),
                    thumb: None,
                    icon: None,
                    description: None,
                },
            );
            MarketItem {
                id: format!("inv-{i}"),
                slug: n.to_lowercase().replace(' ', "_"),
                game_ref: None,
                tags: vec!["prime".into()],
                ducats: Some(45),
                max_rank: None,
                vaulted: Some(false),
                trading_tax: Some(2000),
                i18n,
            }
        })
        .collect();
    cache.upsert_items(&items, "en").expect("upsert");

    let eq_family: Vec<String> = cache
        .find_related_component_items("Equinox Prime Neuroptics Blueprint")
        .expect("equinox family")
        .into_iter()
        .map(|i| i.name)
        .collect();
    assert_eq!(
        eq_family,
        vec![
            "Equinox Prime Set",
            "Equinox Prime Blueprint",
            "Equinox Prime Chassis Blueprint",
            "Equinox Prime Neuroptics Blueprint",
            "Equinox Prime Systems Blueprint",
        ]
    );

    let ak_family: Vec<String> = cache
        .find_related_component_items("Akarius Prime Blueprint")
        .expect("akarius family")
        .into_iter()
        .map(|i| i.name)
        .collect();
    assert_eq!(
        ak_family,
        vec![
            "Akarius Prime Set",
            "Akarius Prime Blueprint",
            "Akarius Prime Barrel",
            "Akarius Prime Link",
            "Akarius Prime Receiver",
        ]
    );

    let bv_family: Vec<String> = cache
        .find_related_component_items("Braton Vandal Receiver")
        .expect("braton vandal family")
        .into_iter()
        .map(|i| i.name)
        .collect();
    assert_eq!(bv_family.len(), 5);
    assert!(bv_family.iter().all(|n| n.starts_with("Braton Vandal")));

    assert!(cache
        .find_related_component_items("Forma Blueprint")
        .expect("forma")
        .is_empty());
    assert!(cache
        .find_related_component_items("Serration")
        .expect("serration")
        .is_empty());

    let akarius_lines = vec![
        platform::OcrLine {
            text: "Boar Prime Blueprint".into(),
            distance_px: 45.0,
            min_x: 110.0,
            max_x: 240.0,
            min_y: 220.0,
            max_y: 238.0,
            center_x: 175.0,
            center_y: 229.0,
        },
        platform::OcrLine {
            text: "AKARIUS PRIME BLUEPRINT".into(),
            distance_px: 120.0,
            min_x: 380.0,
            max_x: 590.0,
            min_y: 120.0,
            max_y: 140.0,
            center_x: 485.0,
            center_y: 130.0,
        },
        platform::OcrLine {
            text: "2,500".into(),
            distance_px: 130.0,
            min_x: 400.0,
            max_x: 450.0,
            min_y: 155.0,
            max_y: 172.0,
            center_x: 425.0,
            center_y: 163.0,
        },
        platform::OcrLine {
            text: "Mastered".into(),
            distance_px: 140.0,
            min_x: 400.0,
            max_x: 475.0,
            min_y: 176.0,
            max_y: 192.0,
            center_x: 437.0,
            center_y: 184.0,
        },
        platform::OcrLine {
            text: "Can be exchanged for 100 Ducats".into(),
            distance_px: 180.0,
            min_x: 380.0,
            max_x: 585.0,
            min_y: 270.0,
            max_y: 288.0,
            center_x: 482.0,
            center_y: 279.0,
        },
        platform::OcrLine {
            text: "Akarius Prime Barrel".into(),
            distance_px: 195.0,
            min_x: 425.0,
            max_x: 560.0,
            min_y: 330.0,
            max_y: 346.0,
            center_x: 492.0,
            center_y: 338.0,
        },
        platform::OcrLine {
            text: "Akarius Prime Receiver".into(),
            distance_px: 210.0,
            min_x: 425.0,
            max_x: 575.0,
            min_y: 365.0,
            max_y: 381.0,
            center_x: 500.0,
            center_y: 373.0,
        },
        platform::OcrLine {
            text: "PREVIEW".into(),
            distance_px: 260.0,
            min_x: 540.0,
            max_x: 605.0,
            min_y: 430.0,
            max_y: 446.0,
            center_x: 572.0,
            center_y: 438.0,
        },
    ];
    let out_ak = cache
        .match_ocr_lines(&akarius_lines, None, 5)
        .expect("match akarius");
    assert_eq!(
        out_ak.matches.first().map(|m| m.name.as_str()),
        Some("Akarius Prime Blueprint")
    );

    let equinox_lines = vec![
        platform::OcrLine {
            text: "Quassus Prime Blueprint".into(),
            distance_px: 40.0,
            min_x: 90.0,
            max_x: 210.0,
            min_y: 340.0,
            max_y: 358.0,
            center_x: 150.0,
            center_y: 349.0,
        },
        platform::OcrLine {
            text: "EQUINOX PRIME NEUROPTICS".into(),
            distance_px: 130.0,
            min_x: 240.0,
            max_x: 500.0,
            min_y: 62.0,
            max_y: 80.0,
            center_x: 370.0,
            center_y: 71.0,
        },
        platform::OcrLine {
            text: "BLUEPRINT".into(),
            distance_px: 135.0,
            min_x: 240.0,
            max_x: 340.0,
            min_y: 84.0,
            max_y: 102.0,
            center_x: 290.0,
            center_y: 93.0,
        },
        platform::OcrLine {
            text: "3,500".into(),
            distance_px: 150.0,
            min_x: 268.0,
            max_x: 318.0,
            min_y: 122.0,
            max_y: 138.0,
            center_x: 293.0,
            center_y: 130.0,
        },
        platform::OcrLine {
            text: "Neuroptics component of the Equinox".into(),
            distance_px: 170.0,
            min_x: 240.0,
            max_x: 510.0,
            min_y: 162.0,
            max_y: 180.0,
            center_x: 375.0,
            center_y: 171.0,
        },
        platform::OcrLine {
            text: "Can be exchanged for 45 Ducats".into(),
            distance_px: 190.0,
            min_x: 240.0,
            max_x: 500.0,
            min_y: 224.0,
            max_y: 242.0,
            center_x: 370.0,
            center_y: 233.0,
        },
    ];
    let out_eq = cache
        .match_ocr_lines(&equinox_lines, None, 5)
        .expect("match equinox");
    assert_eq!(
        out_eq.matches.first().map(|m| m.name.as_str()),
        Some("Equinox Prime Neuroptics Blueprint")
    );

    let aklex_tab_lines = vec![
        platform::OcrLine {
            text: "AKLEX PRIME BLUEPRINT Tab".into(),
            distance_px: 10.0,
            min_x: 20.0,
            max_x: 290.0,
            min_y: 12.0,
            max_y: 34.0,
            center_x: 155.0,
            center_y: 23.0,
        },
        platform::OcrLine {
            text: "2,500".into(),
            distance_px: 40.0,
            min_x: 42.0,
            max_x: 92.0,
            min_y: 52.0,
            max_y: 70.0,
            center_x: 67.0,
            center_y: 61.0,
        },
        platform::OcrLine {
            text: "Mastered".into(),
            distance_px: 65.0,
            min_x: 42.0,
            max_x: 118.0,
            min_y: 76.0,
            max_y: 94.0,
            center_x: 80.0,
            center_y: 85.0,
        },
    ];
    let out_aklex = cache
        .match_ocr_lines_ex(&aklex_tab_lines, None, true, 5)
        .expect("match aklex tab");
    assert_eq!(
        out_aklex.matches.first().map(|m| m.name.as_str()),
        Some("Aklex Prime Blueprint")
    );

    let corvas_partial = vec![platform::OcrLine {
        text: "Corvas Prime".into(),
        distance_px: 10.0,
        min_x: 100.0,
        max_x: 210.0,
        min_y: 100.0,
        max_y: 118.0,
        center_x: 155.0,
        center_y: 109.0,
    }];
    let out_corvas = cache
        .match_ocr_lines(&corvas_partial, None, 5)
        .expect("match corvas partial");
    assert!(out_corvas.matches.is_empty());

    let nezha_crop = vec![
        platform::OcrLine {
            text: "NEZHA PRIME SYSTEMS".into(),
            distance_px: 15.0,
            min_x: 16.0,
            max_x: 250.0,
            min_y: 12.0,
            max_y: 30.0,
            center_x: 133.0,
            center_y: 21.0,
        },
        platform::OcrLine {
            text: "BLUEPRINT".into(),
            distance_px: 35.0,
            min_x: 16.0,
            max_x: 120.0,
            min_y: 34.0,
            max_y: 52.0,
            center_x: 68.0,
            center_y: 43.0,
        },
        platform::OcrLine {
            text: "3,500".into(),
            distance_px: 60.0,
            min_x: 38.0,
            max_x: 88.0,
            min_y: 66.0,
            max_y: 84.0,
            center_x: 63.0,
            center_y: 75.0,
        },
    ];
    let out_nezha = cache
        .match_ocr_lines_ex(&nezha_crop, None, true, 5)
        .expect("match nezha crop");
    assert_eq!(
        out_nezha.matches.first().map(|m| m.name.as_str()),
        Some("Nezha Prime Systems Blueprint")
    );

    let boar_only = vec![platform::OcrLine {
        text: "BOAR PRIME BLUEPRINT".into(),
        distance_px: 5.0,
        min_x: 20.0,
        max_x: 240.0,
        min_y: 12.0,
        max_y: 30.0,
        center_x: 130.0,
        center_y: 21.0,
    }];
    let out_boar = cache
        .match_ocr_lines_ex(&boar_only, None, true, 5)
        .expect("match boar");
    let boar_names: Vec<&str> = out_boar.matches.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(boar_names, vec!["Boar Prime Blueprint"]);

    let dir = std::path::Path::new(
        r"C:\Users\claus.CLARNCPC\.gemini\antigravity\brain\94e9d8e2-63cf-43fd-9af9-2a607ca633bf\.user_uploaded",
    );
    let paddle_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("com.awakenedwarframetrade.app").join("paddle_models"))
        .unwrap_or_else(|| std::env::temp_dir().join("awt_no_paddle"));
    let paddle = PaddleOcrManager::new(paddle_dir);

    let inv_cases: &[(&str, &str)] = &[
        (
            "media_1796222907278_60802b0b.jpg",
            "Equinox Prime Neuroptics Blueprint",
        ),
        (
            "media_1796222920154_f4ff70d4.jpg",
            "Akarius Prime Blueprint",
        ),
        (
            "media_1796222928982_49d0e3f4.jpg",
            "Gara Prime Systems Blueprint",
        ),
        (
            "media_1796222935381_f0bab51b.jpg",
            "Wisp Prime Chassis Blueprint",
        ),
        ("media_1796222941129_8201bfa4.jpg", "Fang Prime Blade"),
        ("media_1796222946819_3a3b502d.jpg", "Astilla Prime Stock"),
    ];

    for &(fname, expected) in inv_cases {
        let path = dir.join(fname);
        if !path.exists() {
            continue;
        }
        let img = image::open(&path).expect("open inv jpg").to_rgba8();
        let (w, h) = img.dimensions();
        let raw = img.into_raw();

        let mut sum_x = 0.0_f64;
        let mut sum_y = 0.0_f64;
        let mut cnt = 0.0_f64;
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let (r, g, b) = (raw[idx], raw[idx + 1], raw[idx + 2]);
                if r > 175 && g < 75 && b > 75 && r.saturating_sub(g) > 110 {
                    sum_x += x as f64;
                    sum_y += y as f64;
                    cnt += 1.0;
                }
            }
        }
        assert!(cnt >= 5.0, "Could not locate cursor in {fname}");
        let cx = sum_x / cnt;
        let cy = sum_y / cnt;

        let frame = platform::CapturedFrame {
            screen_x: 0,
            screen_y: 0,
            width: w,
            height: h,
            cursor_x: cx,
            cursor_y: cy,
            rgba: raw,
        };

        let tbox = ocr::detect_inventory_tooltip_box(&frame).unwrap_or_else(|| {
            panic!("detect_inventory_tooltip_box missed on {fname} (cursor=({cx:.0},{cy:.0}))")
        });
        assert!(tbox.x >= cx - 25.0 && tbox.w >= 110.0 && tbox.h >= 58.0);

        if paddle.models_installed() {
            let cropped = ocr::crop_frame_to_rect(&frame, tbox, 6);
            let ocr_res = paddle.recognize(&cropped).expect("paddle ocr");
            let out = cache
                .match_ocr_lines(&ocr_res.lines, None, 5)
                .expect("match");
            assert_eq!(out.matches.first().map(|m| m.name.as_str()), Some(expected));
        }
    }

    let _ = std::fs::remove_file(&tmp_db);
}

#[test]
fn persists_auth_session_across_reopen_and_json_fallback() {
    let dir = std::env::temp_dir().join("awt_test_auth_persist_ext");
    let _ = std::fs::remove_dir_all(&dir);
    let db_path = dir.join("cache.db");
    let json_path = dir.join("auth_session.json");

    let session1 = AuthSession {
        token: "jwt-token-first".into(),
        user: AuthUser {
            id: "u1".into(),
            ingame_name: "Clarn".into(),
            slug: Some("clarn".into()),
            platform: Some("pc".into()),
            status: None,
            reputation: Some(42),
            avatar: Some("user/avatar/u1.png".into()),
        },
    };
    let session2 = AuthSession {
        token: "jwt-token-second".into(),
        user: AuthUser {
            status: Some("ingame".into()),
            ..session1.user.clone()
        },
    };

    {
        let cache = ItemCache::open(&db_path).expect("open db 1");
        cache.save_auth_session(&session1).expect("save 1");
        assert!(json_path.exists());
        cache.save_auth_session(&session2).expect("save 2");
    }

    {
        let cache = ItemCache::open(&db_path).expect("open db 2");
        let loaded = cache
            .load_auth_session()
            .expect("load 2")
            .expect("session present");
        assert_eq!(loaded.token, "jwt-token-second");
        assert_eq!(loaded.user.ingame_name, "Clarn");
        assert_eq!(loaded.user.status.as_deref(), Some("ingame"));
    }

    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(dir.join("cache.db-wal"));
    let _ = std::fs::remove_file(dir.join("cache.db-shm"));
    {
        let cache = ItemCache::open(&db_path).expect("open db 3");
        let recovered = cache
            .load_auth_session()
            .expect("recover")
            .expect("recovered from json");
        assert_eq!(recovered.token, "jwt-token-second");
        assert_eq!(recovered.user.ingame_name, "Clarn");

        cache.clear_auth_session().expect("clear");
        assert!(!json_path.exists());
        assert!(cache.load_auth_session().expect("load after clear").is_none());
    }

    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn wfm_catalog_overrides_stale_wfcd_untradable_flag_for_peculiar_and_parazon_mods() {
    use awakened_warframe_trade_lib::market::{
        ItemI18n, MarketItem, WfcdMod, WfcdModLevelStat,
    };
    use awakened_warframe_trade_lib::ocr::ParsedModCard;
    use std::collections::HashMap;

    let dir = std::env::temp_dir().join(format!(
        "awt_wfcd_tradable_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let db_path = dir.join("cache.db");
    let cache = ItemCache::open(&db_path).expect("open db");

    let mk_item = |id: &str, slug: &str, name: &str| MarketItem {
        id: id.into(),
        slug: slug.into(),
        game_ref: None,
        tags: vec!["mod".into()],
        ducats: None,
        max_rank: Some(5),
        vaulted: None,
        trading_tax: Some(2000),
        i18n: HashMap::from([(
            "en".into(),
            ItemI18n {
                name: name.into(),
                description: None,
                icon: None,
                thumb: None,
            },
        )]),
    };

    cache
        .upsert_items(
            &[
                mk_item("id-peculiar", "peculiar_bloom", "Peculiar Bloom"),
                mk_item("id-fass", "fass", "Fass"),
            ],
            "en",
        )
        .expect("upsert items");

    // Simulate WFCD Mods.json erroneously marking Peculiar & Parazon Requiem mods as `tradable: false`
    cache
        .upsert_wfcd_mods(&[
            WfcdMod {
                name: "Peculiar Bloom".into(),
                unique_name: "/Lotus/Upgrades/Mods/PeculiarBloom".into(),
                compat_name: Some("WARFRAME".into()),
                mod_type: Some("Warframe Mod".into()),
                description: None,
                tradable: false,
                level_stats: vec![WfcdModLevelStat {
                    stats: vec!["Critical hits cause flowers to grow from the wounds.".into()],
                }],
            },
            WfcdMod {
                name: "Fass".into(),
                unique_name: "/Lotus/Upgrades/Mods/Immortal/ImmortalSevenMod".into(),
                compat_name: Some("PARAZON".into()),
                mod_type: Some("Parazon Mod".into()),
                description: None,
                tradable: false,
                level_stats: vec![WfcdModLevelStat {
                    stats: vec!["Chaos reigns in the void".into()],
                }],
            },
        ])
        .expect("upsert wfcd mods");

    for (title, cat, expected_slug) in [
        ("Peculiar Bloom", "WARFRAME", "peculiar_bloom"),
        ("Fass", "PARAZON", "fass"),
    ] {
        let card = ParsedModCard {
            title_lines: vec![title.into()],
            stats: vec![],
            description_lines: vec![],
            category: Some(cat.into()),
            detected_rank: None,
            is_riven: false,
            riven: None,
            card_center_x: Some(0.0),
            footer_rect: None,
        };
        let outcome = cache
            .match_ocr_lines_ex(&[], Some(&card), false, 5)
            .expect("match");
        assert!(
            outcome.untradable_name.is_none(),
            "{title} should NOT be marked untradable when listed on Warframe.market"
        );
        assert_eq!(
            outcome.matches.first().map(|m| m.slug.as_str()),
            Some(expected_slug),
            "{title} should resolve to WFM slug {expected_slug}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn relic_ocr_fuzzy_prefix_never_confuses_paris_with_wisp() {
    let dir = std::env::temp_dir().join(format!(
        "awt_relic_prefix_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let cache = ItemCache::open(&dir.join("test.sqlite")).expect("open cache");

    let names = [
        ("paris_prime_blueprint", "Paris Prime Blueprint", Some(15)),
        ("wisp_prime_blueprint", "Wisp Prime Blueprint", Some(100)),
        ("zylok_prime_receiver", "Zylok Prime Receiver", Some(45)),
        ("ash_prime_blueprint", "Ash Prime Blueprint", Some(45)),
        ("volt_prime_blueprint", "Volt Prime Blueprint", Some(45)),
    ];
    let items: Vec<MarketItem> = names
        .iter()
        .map(|&(slug, name, ducats)| {
            let mut i18n = HashMap::new();
            i18n.insert(
                "en".to_string(),
                ItemI18n {
                    name: name.to_string(),
                    thumb: None,
                    icon: None,
                    description: None,
                },
            );
            MarketItem {
                id: slug.to_string(),
                slug: slug.to_string(),
                game_ref: None,
                tags: vec!["prime".to_string(), "blueprint".to_string()],
                max_rank: None,
                ducats,
                vaulted: Some(false),
                trading_tax: Some(2000),
                i18n,
            }
        })
        .collect();
    cache.upsert_items(&items, "en").expect("upsert");

    for ocr_variant in [
        "Paris Prime Blueprint",
        "Pans Prime Blueprint",
        "aris Prime Blueprint",
        "Pars Prime Blueprint",
        "Pans Prirne Blueprint",
    ] {
        let lines = vec![platform::OcrLine {
            text: ocr_variant.into(),
            distance_px: 0.0,
            min_x: 700.0,
            max_x: 860.0,
            min_y: 420.0,
            max_y: 440.0,
            center_x: 780.0,
            center_y: 430.0,
        }];
        let matched = cache
            .match_relic_reward_ocr_lines(&lines, 1000.0, None)
            .expect("match");
        assert_eq!(
            matched.first().map(|m| m.name.as_str()),
            Some("Paris Prime Blueprint"),
            "OCR variant '{ocr_variant}' should match Paris Prime Blueprint, got {matched:?}"
        );
    }

    // Garbled prefix must NOT hallucinate Wisp Prime Blueprint just because `" prime blueprint"` matches
    let garbled = vec![platform::OcrLine {
        text: "wrs Prime Blueprint".into(),
        distance_px: 0.0,
        min_x: 700.0,
        max_x: 860.0,
        min_y: 420.0,
        max_y: 440.0,
        center_x: 780.0,
        center_y: 430.0,
    }];
    let matched_garbled = cache
        .match_relic_reward_ocr_lines(&garbled, 1000.0, None)
        .expect("match");
    assert!(
        matched_garbled.is_empty(),
        "Garbled prefix should not hallucinate Wisp Prime Blueprint, got {matched_garbled:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
