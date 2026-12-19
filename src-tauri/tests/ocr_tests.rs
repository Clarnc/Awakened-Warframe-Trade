use awakened_warframe_trade_lib::market::{CachedRivenAttribute, CachedRivenWeapon};
use awakened_warframe_trade_lib::ocr::mod_parser::{
    finalize_stat, join_title_lines, parse_mod_card, parse_stat_start,
};
use awakened_warframe_trade_lib::ocr::riven_parser::extract_re_rolls;
use awakened_warframe_trade_lib::ocr::{
    decode_riven_name, detect_hovered_mod_box, detect_inventory_tooltip_box, detect_rank_from_pips,
    parse_riven_card, PaddleOcrManager, ParsedStat, PixelRect,
};
use awakened_warframe_trade_lib::platform::{CapturedFrame, OcrLine, OcrResult};

#[test]
fn formats_ppocr_ctc_dictionary_with_blank_and_space() {
    let raw = "0\r\n1\r\nA\r\nB\r\n";
    let formatted = PaddleOcrManager::format_ctc_dict(raw);
    let keys: Vec<&str> = formatted.split('\n').collect();
    assert_eq!(keys, vec!["#", "0", "1", "A", "B", " "]);
}

#[test]
fn decodes_3_stat_hyphenated_riven_names() {
    let stats = decode_riven_name("Sati-toxiata", &[], Some(false));
    let slugs: Vec<&str> = stats.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs,
        vec!["multishot", "toxin_damage", "base_damage_/_melee_damage"]
    );

    let stats2 = decode_riven_name("Acri-hexacan", &[], Some(false));
    let slugs2: Vec<&str> = stats2.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs2,
        vec!["critical_damage", "status_chance", "multishot"]
    );
}

#[test]
fn decodes_2_stat_riven_names() {
    let stats = decode_riven_name("Critatis", &[], Some(false));
    let slugs: Vec<&str> = stats.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs, vec!["critical_chance", "critical_damage"]);

    let stats2 = decode_riven_name("Visican", &[], Some(false));
    let slugs2: Vec<&str> = stats2.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs2, vec!["base_damage_/_melee_damage", "multishot"]);
}

#[test]
fn ocr_stats_are_not_duplicated_by_garbled_name_decode() {
    let weapons = vec![CachedRivenWeapon {
        id: "1".into(),
        slug: "ceramic_dagger".into(),
        name: "Ceramic Dagger".into(),
        riven_type: Some("melee".into()),
        disposition: Some(1.4),
        req_mastery_rank: Some(7),
        thumb: None,
    }];
    let ocr_stats = vec![
        ParsedStat {
            value: 38.4,
            positive: true,
            sign_explicit: true,
            unit: None,
            raw_label: "Initial Combo".into(),
            riven_attr_slug: Some("channeling_damage".into()),
            riven_attr_name: Some("Initial Combo".into()),
        },
        ParsedStat {
            value: 80.6,
            positive: true,
            sign_explicit: true,
            unit: Some("%".into()),
            raw_label: "Damage".into(),
            riven_attr_slug: Some("base_damage_/_melee_damage".into()),
            riven_attr_name: Some("Damage".into()),
        },
    ];

    let parsed = parse_riven_card(
        &["Ceramic Dagger Paradra".into()],
        &["Ceramic Dagger Paradra".into(), "MR 10  70".into()],
        &ocr_stats,
        &weapons,
        &[],
        true,
    )
    .unwrap();

    assert_eq!(parsed.stats.len(), 2);
    assert_eq!(parsed.re_rolls, Some(70));
    assert_eq!(parsed.stats[0].slug, "channeling_damage");
    assert_eq!(parsed.stats[0].value, Some(38.4));
    assert_eq!(parsed.stats[1].slug, "base_damage_/_melee_damage");
    assert_eq!(parsed.stats[1].value, Some(80.6));
}

#[test]
fn decodes_2026_spliced_riven_names() {
    let s1 = decode_riven_name("Acri-satisco", &[], Some(false));
    let slugs1: Vec<&str> = s1.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(slugs1, vec!["critical_damage", "multishot", "viral_damage"]);

    let s2 = decode_riven_name("Cari-satiata", &[], Some(false));
    let slugs2: Vec<&str> = s2.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs2,
        vec!["viral_damage", "multishot", "base_damage_/_melee_damage"]
    );

    let s3 = decode_riven_name("Sati-enicron", &[], Some(false));
    let slugs3: Vec<&str> = s3.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs3,
        vec!["multishot", "weak_point_damage", "critical_chance"]
    );

    let s4 = decode_riven_name("Sati-enitis", &[], Some(false));
    let slugs4: Vec<&str> = s4.iter().map(|s| s.slug.as_str()).collect();
    assert_eq!(
        slugs4,
        vec!["multishot", "weak_point_damage", "critical_damage"]
    );
}

#[test]
fn mr_line_alone_is_not_misread_as_rerolls() {
    assert_eq!(
        extract_re_rolls(&["Furis Eni-satiata".into(), "MR 10".into()]),
        None
    );
    assert_eq!(extract_re_rolls(&["MR 10".into(), "O 42".into()]), Some(42));
    assert_eq!(extract_re_rolls(&["MR 11  154".into()]), Some(154));
}

#[test]
fn detects_exact_rank_from_synthetic_8_cyan_pips() {
    let w = 300usize;
    let h = 200usize;
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4] = 18;
        rgba[i * 4 + 1] = 20;
        rgba[i * 4 + 2] = 26;
        rgba[i * 4 + 3] = 255;
    }

    let center_x = 150.0;
    let footer = PixelRect {
        x: 110.0,
        y: 40.0,
        w: 80.0,
        h: 20.0,
    };
    let pip_y = 110usize;
    let spacing = 20.0;

    for idx in 0..8usize {
        let px = (center_x + (idx as f64 - 3.5) * spacing).round() as usize;
        let is_lit = idx < 5;
        for dy in -4isize..=4 {
            for dx in -4isize..=4 {
                if dx.abs() + dy.abs() <= 4 {
                    let xx = (px as isize + dx) as usize;
                    let yy = (pip_y as isize + dy) as usize;
                    let base = (yy * w + xx) * 4;
                    if is_lit {
                        rgba[base] = 70;
                        rgba[base + 1] = 225;
                        rgba[base + 2] = 250;
                    } else {
                        rgba[base] = 165;
                        rgba[base + 1] = 165;
                        rgba[base + 2] = 165;
                    }
                }
            }
        }
    }

    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: 150.0,
        cursor_y: 80.0,
        rgba,
    };

    let rank = detect_rank_from_pips(&frame, center_x, footer, 8, true);
    assert_eq!(rank, Some(5));
}

#[test]
fn handles_inflated_paddle_footer_and_bloomed_max_rank_pips() {
    let w = 280usize;
    let h = 180usize;
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4] = 22;
        rgba[i * 4 + 1] = 20;
        rgba[i * 4 + 2] = 30;
        rgba[i * 4 + 3] = 255;
    }

    for gx in [55usize, 66, 77, 88] {
        for y in 36..49 {
            for x in gx..(gx + 7) {
                let is_stroke = y == 36 || y == 48 || x == gx || x == gx + 6;
                if is_stroke {
                    let b = (y * w + x) * 4;
                    rgba[b] = 170;
                    rgba[b + 1] = 145;
                    rgba[b + 2] = 215;
                }
            }
        }
    }

    let center_x = 140.0;
    let pip_y = 84usize;
    for x in 90..=190 {
        for dy in -3isize..=3 {
            let yy = (pip_y as isize + dy) as usize;
            let base = (yy * w + x) * 4;
            let falloff = (3 - dy.abs()) as u8;
            rgba[base] = 110 + falloff * 18;
            rgba[base + 1] = 185 + falloff * 20;
            rgba[base + 2] = 225 + falloff * 10;
        }
    }

    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: center_x,
        cursor_y: 20.0,
        rgba,
    };
    let inflated_footer = PixelRect {
        x: 48.0,
        y: 30.0,
        w: 58.0,
        h: 26.0,
    };
    let rank = detect_rank_from_pips(&frame, center_x, inflated_footer, 8, true);
    assert_eq!(rank, Some(8));
}

#[test]
fn detects_synthetic_hovered_mod_description_box_and_riven_border() {
    let w = 600usize;
    let h = 560usize;
    let mut rgba = vec![85u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = 255;
    }

    for y in 90..260 {
        for x in 180..420 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 140;
            rgba[idx + 1] = 155;
            rgba[idx + 2] = 165;
        }
    }
    for y in 256..438 {
        for x in 164..436 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 175;
            rgba[idx + 1] = 115;
            rgba[idx + 2] = 220;
        }
    }
    for y in 260..420 {
        for x in 180..420 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 18;
            rgba[idx + 1] = 18;
            rgba[idx + 2] = 26;
        }
    }
    for &ty in &[285usize, 315, 340, 365, 395] {
        for y in ty..(ty + 6) {
            for x in 205..395 {
                let idx = (y * w + x) * 4;
                rgba[idx] = 215;
                rgba[idx + 1] = 185;
                rgba[idx + 2] = 245;
            }
        }
    }

    let frame = CapturedFrame {
        screen_x: 100,
        screen_y: 100,
        width: w as u32,
        height: h as u32,
        cursor_x: 205.0,
        cursor_y: 130.0,
        rgba,
    };

    assert!(detect_inventory_tooltip_box(&frame).is_none());
    let detected = detect_hovered_mod_box(&frame).expect("should detect hovered mod box");
    assert!(detected.is_riven_border);
    assert!((detected.desc_box.x - 180.0).abs() <= 6.0);
    assert!((detected.desc_box.y - 260.0).abs() <= 6.0);
    assert!((detected.desc_box.w - 240.0).abs() <= 12.0);
    assert!((detected.desc_box.h - 160.0).abs() <= 12.0);
}

#[test]
fn detects_bottom_clipped_tall_inventory_tooltip() {
    let w = 880usize;
    let h = 680usize;
    let mut rgba = vec![12u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = 255;
    }
    for y in 320..h {
        for x in 470..=800 {
            let idx = (y * w + x) * 4;
            let is_border = y == 320 || x == 470 || x == 800;
            let v = if is_border { 72u8 } else { 18u8 };
            rgba[idx] = v;
            rgba[idx + 1] = v;
            rgba[idx + 2] = v;
        }
    }
    for y in 334..348 {
        for x in 486..730 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 230;
            rgba[idx + 1] = 230;
            rgba[idx + 2] = 230;
        }
    }
    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: 440.0,
        cursor_y: 340.0,
        rgba,
    };
    let tbox = detect_inventory_tooltip_box(&frame)
        .expect("should detect bottom-clipped tall blueprint tooltip");
    assert!((tbox.x - 470.0).abs() <= 4.0);
    assert!((tbox.y - 320.0).abs() <= 4.0);
    assert!((tbox.w - 330.0).abs() <= 6.0);
    assert!(tbox.h >= 340.0);
}

#[test]
fn tooltip_detector_ignores_collapsed_riven_neighbors_and_mods_header_boxes() {
    let w = 880usize;
    let h = 680usize;
    let mut rgba = vec![18u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = 255;
    }

    for y in 20..120 {
        for x in 460..700 {
            let idx = (y * w + x) * 4;
            let border = y == 20 || y == 119 || x == 460 || x == 699;
            let v = if border { 95u8 } else { 14u8 };
            rgba[idx] = v;
            rgba[idx + 1] = v;
            rgba[idx + 2] = v;
        }
    }
    for y in 280..375 {
        for x in 200..400 {
            let idx = (y * w + x) * 4;
            let border = y <= 284 || y >= 370 || x <= 204 || x >= 395;
            if border {
                rgba[idx] = 175;
                rgba[idx + 1] = 110;
                rgba[idx + 2] = 225;
            } else {
                rgba[idx] = 20;
                rgba[idx + 1] = 18;
                rgba[idx + 2] = 28;
            }
        }
    }
    for y in 300..312 {
        for x in 225..375 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 210;
            rgba[idx + 1] = 180;
            rgba[idx + 2] = 240;
        }
    }

    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: 440.0,
        cursor_y: 340.0,
        rgba,
    };

    assert!(detect_inventory_tooltip_box(&frame).is_none());
}

#[test]
fn detects_gold_rare_mod_with_thin_dark_border_and_olive_bg() {
    let w = 600usize;
    let h = 560usize;
    let mut rgba = vec![92u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = 255;
    }

    for y in 100..270 {
        for x in 180..412 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 145;
            rgba[idx + 1] = 135;
            rgba[idx + 2] = 95;
        }
    }
    for y in 270..382 {
        for x in 180..412 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 54;
            rgba[idx + 1] = 40;
            rgba[idx + 2] = 26;
        }
    }
    for &ty in &[284usize, 314, 336, 360] {
        for y in ty..(ty + 6) {
            for x in 204..388 {
                let idx = (y * w + x) * 4;
                rgba[idx] = 210;
                rgba[idx + 1] = 190;
                rgba[idx + 2] = 105;
            }
        }
    }

    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: 340.0,
        cursor_y: 230.0,
        rgba,
    };

    let detected = detect_hovered_mod_box(&frame).expect("should detect Gold rare mod");
    assert!(!detected.is_riven_border);
    assert!((detected.desc_box.x - 180.0).abs() <= 8.0);
    assert!((detected.desc_box.y - 270.0).abs() <= 8.0);
    assert!((detected.desc_box.w - 232.0).abs() <= 14.0);
    assert!((detected.desc_box.h - 112.0).abs() <= 14.0);
}

#[test]
fn dense_hovered_riven_beats_collapsed_riven_directly_below() {
    let w = 640usize;
    let h = 620usize;
    let mut rgba = vec![85u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4 + 3] = 255;
    }

    for y in 60..220 {
        for x in 180..410 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 135;
            rgba[idx + 1] = 145;
            rgba[idx + 2] = 155;
        }
    }
    for y in 216..428 {
        for x in 166..424 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 175;
            rgba[idx + 1] = 115;
            rgba[idx + 2] = 220;
        }
    }
    for y in 220..410 {
        for x in 180..410 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 18;
            rgba[idx + 1] = 16;
            rgba[idx + 2] = 28;
        }
    }
    for &ty in &[232usize, 254, 276, 298, 320, 342, 364, 388] {
        for y in ty..(ty + 11) {
            for x in 192..398 {
                let idx = (y * w + x) * 4;
                rgba[idx] = 215;
                rgba[idx + 1] = 185;
                rgba[idx + 2] = 245;
            }
        }
    }

    for y in 436..542 {
        for x in 166..424 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 175;
            rgba[idx + 1] = 115;
            rgba[idx + 2] = 220;
        }
    }
    for y in 444..530 {
        for x in 180..410 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 18;
            rgba[idx + 1] = 16;
            rgba[idx + 2] = 28;
        }
    }
    for y in 482..492 {
        for x in 205..385 {
            let idx = (y * w + x) * 4;
            rgba[idx] = 215;
            rgba[idx + 1] = 185;
            rgba[idx + 2] = 245;
        }
    }

    let frame = CapturedFrame {
        screen_x: 0,
        screen_y: 0,
        width: w as u32,
        height: h as u32,
        cursor_x: 385.0,
        cursor_y: 255.0,
        rgba,
    };

    let detected = detect_hovered_mod_box(&frame).expect("should lock onto hovered Riven");
    assert!(detected.is_riven_border);
    assert!(detected.desc_box.y < 240.0);
    assert!(detected.desc_box.h >= 150.0);
    assert!((detected.desc_box.x - 180.0).abs() <= 10.0);
}

#[test]
fn repairs_warframe_glyphs_and_recoil_polarity() {
    let s1 = parse_stat_start("+145.270 Critical Chance").unwrap();
    assert_eq!(s1.value, 145.2);
    assert_eq!(s1.unit.as_deref(), Some("%"));
    assert!(s1.positive);

    let s2 = parse_stat_start("+88.5 0/0 Multishot").unwrap();
    assert_eq!(s2.value, 88.5);
    assert_eq!(s2.unit.as_deref(), Some("%"));

    let s3 = parse_stat_start("+62.1% YPuncture").unwrap();
    assert_eq!(s3.raw_label, "Puncture");

    let s4 = finalize_stat(parse_stat_start("-48.5% Weapon Recoil").unwrap(), &[]).unwrap();
    assert!(s4.positive);

    let s5 = finalize_stat(parse_stat_start("+48.5% Weapon Recoil").unwrap(), &[]).unwrap();
    assert!(!s5.positive);
}

#[test]
fn joins_hyphenated_wrapped_riven_titles() {
    let joined = join_title_lines(&["Ack & Brunt Cari-".into(), "cronitis".into()]);
    assert_eq!(joined, "Ack & Brunt Cari-cronitis");

    let joined2 = join_title_lines(&["Acceltra".into(), "Eni-satitis".into()]);
    assert_eq!(joined2, "Acceltra Eni-satitis");
}

#[test]
fn parses_negative_and_clipped_faction_damage_stats() {
    let attrs = vec![
        CachedRivenAttribute {
            id: "1".into(),
            slug: "damage_vs_infested".into(),
            name: "Damage vs. Infested".into(),
            group: Some("default".into()),
            positive_only: false,
            negative_only: false,
            unit: Some("multiply".into()),
            prefix: Some("Pura".into()),
            suffix: Some("ada".into()),
        },
        CachedRivenAttribute {
            id: "2".into(),
            slug: "damage_vs_grineer".into(),
            name: "Damage vs. Grineer".into(),
            group: Some("default".into()),
            positive_only: false,
            negative_only: false,
            unit: Some("multiply".into()),
            prefix: Some("Argi".into()),
            suffix: Some("con".into()),
        },
    ];

    let neg = finalize_stat(parse_stat_start("x0.63 Damage to Infec").unwrap(), &attrs).unwrap();
    assert!(!neg.positive);
    assert_eq!(neg.value, 0.63);
    assert_eq!(neg.unit.as_deref(), Some("x"));
    assert_eq!(neg.riven_attr_slug.as_deref(), Some("damage_vs_infested"));

    let bare =
        finalize_stat(parse_stat_start("0.64 Damage to Infested").unwrap(), &attrs).unwrap();
    assert!(!bare.positive);
    assert_eq!(bare.riven_attr_slug.as_deref(), Some("damage_vs_infested"));

    let pos =
        finalize_stat(parse_stat_start("xI.45 Damage to Grineer").unwrap(), &attrs).unwrap();
    assert!(pos.positive);
    assert_eq!(pos.value, 1.45);
    assert_eq!(pos.riven_attr_slug.as_deref(), Some("damage_vs_grineer"));
}

#[test]
fn parses_imperator_eni_cronican_weak_point_damage_and_wrapped_bows() {
    let mk_line = |text: &str, y: f64| OcrLine {
        text: text.into(),
        center_x: 138.0,
        center_y: y,
        min_x: 16.0,
        max_x: 260.0,
        min_y: y - 9.0,
        max_y: y + 9.0,
        distance_px: (y - 120.0).abs(),
    };
    let ocr = OcrResult {
        lines: vec![
            mk_line("Imperator Eni-", 22.0),
            mk_line("cronican", 46.0),
            mk_line("+61.5% Multishot", 74.0),
            mk_line("+63.7% Fire Rate (x2 for", 96.0),
            mk_line("Bows", 116.0),
            mk_line("+276.1% Weak Point", 138.0),
            mk_line("Damage", 158.0),
            mk_line("-90.8% Status Duration", 180.0),
            mk_line("MR8", 216.0),
            mk_line("101", 219.0),
        ],
        raw_text: String::new(),
        cursor_x: 138.0,
        cursor_y: 120.0,
    };
    let weapons = vec![CachedRivenWeapon {
        id: "w1".into(),
        slug: "imperator".into(),
        name: "Imperator".into(),
        riven_type: Some("archgun".into()),
        disposition: Some(1.0),
        req_mastery_rank: None,
        thumb: None,
    }];
    let attrs = vec![
        CachedRivenAttribute {
            id: "a1".into(),
            slug: "multishot".into(),
            name: "Multishot".into(),
            group: None,
            positive_only: false,
            negative_only: false,
            unit: Some("percent".into()),
            prefix: Some("Sati".into()),
            suffix: Some("can".into()),
        },
        CachedRivenAttribute {
            id: "a2".into(),
            slug: "fire_rate_/_attack_speed".into(),
            name: "Fire Rate / Attack Speed".into(),
            group: None,
            positive_only: false,
            negative_only: false,
            unit: Some("percent".into()),
            prefix: Some("Croni".into()),
            suffix: Some("dra".into()),
        },
        CachedRivenAttribute {
            id: "a3".into(),
            slug: "weak_point_critical_chance".into(),
            name: "Weak Point Critical Chance".into(),
            group: None,
            positive_only: false,
            negative_only: false,
            unit: Some("percent".into()),
            prefix: None,
            suffix: None,
        },
        CachedRivenAttribute {
            id: "a4".into(),
            slug: "status_duration".into(),
            name: "Status Duration".into(),
            group: None,
            positive_only: false,
            negative_only: false,
            unit: Some("percent".into()),
            prefix: Some("Deci".into()),
            suffix: Some("des".into()),
        },
    ];

    let parsed = parse_mod_card(&ocr, &weapons, &attrs, Some(138.0), true).unwrap();
    assert!(parsed.is_riven);
    let riven = parsed.riven.as_ref().unwrap();
    assert_eq!(riven.weapon_slug.as_deref(), Some("imperator"));
    assert_eq!(riven.riven_name, "Eni-cronican");
    assert_eq!(riven.mastery_rank, Some(8));
    assert_eq!(riven.re_rolls, Some(101));

    let fr = parsed
        .stats
        .iter()
        .find(|s| s.riven_attr_slug.as_deref() == Some("fire_rate_/_attack_speed"))
        .expect("fire rate parsed cleanly");
    assert!((fr.value - 63.7).abs() < 0.01);
    assert!(fr.positive);

    let wp = parsed
        .stats
        .iter()
        .find(|s| s.riven_attr_slug.as_deref() == Some("weak_point_damage"))
        .expect("weak point damage matched");
    assert!((wp.value - 276.1).abs() < 0.01);
    assert!(parsed
        .stats
        .iter()
        .all(|s| s.riven_attr_slug.as_deref() != Some("weak_point_critical_chance")));
}

#[test]
fn recovers_percentage_stat_when_leading_plus_sign_is_clipped() {
    let st = parse_stat_start("93.2% Fire Rate (x2 for").expect("should parse clipped +");
    assert!(st.positive);
    assert!((st.value - 93.2).abs() < 0.01);
    assert_eq!(st.unit.as_deref(), Some("%"));
    assert_eq!(st.raw_label, "Fire Rate");
}

#[test]
fn matches_classic_riven_stats_even_when_sqlite_attr_catalog_is_empty() {
    let mk = |text: &str, y: f64| OcrLine {
        text: text.into(),
        distance_px: 0.0,
        min_x: 30.0,
        max_x: 260.0,
        min_y: y - 9.0,
        max_y: y + 9.0,
        center_x: 145.0,
        center_y: y,
    };
    let ocr = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk("Akarius Visi-satitox", 20.0),
            mk("+271.3% Damage", 48.0),
            mk("+92.5% Toxin", 70.0),
            mk("+137.2% Multishot", 92.0),
            mk("-103.8% Impact", 114.0),
            mk("MR 8", 142.0),
        ],
        cursor_x: 145.0,
        cursor_y: 40.0,
    };
    let parsed = parse_mod_card(&ocr, &[], &[], Some(145.0), true).unwrap();
    assert!(parsed.is_riven);
    let riv = parsed.riven.as_ref().unwrap();
    assert_eq!(riv.stats.len(), 4);
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "base_damage_/_melee_damage" && s.value == Some(271.3)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "toxin_damage" && s.value == Some(92.5)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "multishot" && s.value == Some(137.2)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "impact_damage" && !s.positive && s.value == Some(-103.8)));
}

#[test]
fn merges_split_horizontal_ocr_segments_and_repairs_digit_confusions() {
    let mk_box = |text: &str, x0: f64, x1: f64, y: f64| OcrLine {
        text: text.into(),
        distance_px: 0.0,
        min_x: x0,
        max_x: x1,
        min_y: y - 8.0,
        max_y: y + 8.0,
        center_x: (x0 + x1) * 0.5,
        center_y: y,
    };
    let ocr = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_box("Akarius Visi-satitox", 30.0, 240.0, 20.0),
            mk_box("+l37.2% Multishot", 35.0, 235.0, 48.0),
            mk_box("Toxin", 145.0, 210.0, 68.5),
            mk_box("+92.5%", 55.0, 125.0, 70.0),
            mk_box("t93.2% Fire Rate (x2 for", 35.0, 240.0, 92.0),
            mk_box("Bows)", 110.0, 165.0, 110.0),
            mk_box("Impact", 150.0, 220.0, 131.0),
            mk_box("-1O3.8%", 50.0, 130.0, 132.5),
            mk_box("MR 8", 35.0, 85.0, 162.0),
            mk_box("46", 205.0, 235.0, 161.2),
        ],
        cursor_x: 135.0,
        cursor_y: 40.0,
    };

    let parsed = parse_mod_card(&ocr, &[], &[], Some(135.0), true).unwrap();
    let riv = parsed.riven.as_ref().unwrap();
    assert_eq!(riv.mastery_rank, Some(8));
    assert_eq!(riv.re_rolls, Some(46));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "multishot" && s.value == Some(137.2)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "toxin_damage" && s.value == Some(92.5)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "fire_rate_/_attack_speed" && s.value == Some(93.2)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "impact_damage" && !s.positive && s.value == Some(-103.8)));
}

#[test]
fn parses_riven_splicing_locked_traits_and_european_comma_decimals() {
    let mk_box = |text: &str, x: f64, y: f64| OcrLine {
        text: text.into(),
        distance_px: 0.0,
        min_x: x - 60.0,
        max_x: x + 60.0,
        min_y: y - 8.0,
        max_y: y + 8.0,
        center_x: x,
        center_y: y,
    };
    let ocr = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_box("Tonkor Crita-parcitox", 490.0, 414.0),
            mk_box("+92% Toxin", 489.0, 438.0),
            mk_box("6 +53,5% Ammo", 490.0, 466.0),
            mk_box("Efficiency", 489.0, 483.0),
            mk_box("+182,7% Critical", 490.0, 505.0),
            mk_box("Chance", 490.0, 526.0),
            mk_box("-49,3% Reload Speed", 491.0, 546.0),
            mk_box("MR 10", 414.0, 579.0),
            mk_box("28", 568.0, 579.0),
        ],
        cursor_x: 475.0,
        cursor_y: 380.0,
    };

    let weapons = vec![CachedRivenWeapon {
        id: "tonkor_id".into(),
        slug: "tonkor".into(),
        name: "Tonkor".into(),
        riven_type: Some("rifle".into()),
        disposition: Some(1.3),
        req_mastery_rank: Some(10),
        thumb: None,
    }];

    let parsed = parse_mod_card(&ocr, &weapons, &[], Some(490.0), true).unwrap();
    let riv = parsed.riven.as_ref().unwrap();
    assert_eq!(riv.weapon_slug.as_deref(), Some("tonkor"));
    assert_eq!(riv.mastery_rank, Some(10));
    assert_eq!(riv.re_rolls, Some(28));
    assert_eq!(riv.stats.len(), 4);
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "toxin_damage" && s.value == Some(92.0)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "ammo_efficiency" && s.value == Some(53.5)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "critical_chance" && s.value == Some(182.7)));
    assert!(riv
        .stats
        .iter()
        .any(|s| s.slug == "reload_speed" && !s.positive && s.value == Some(-49.3)));
}

#[test]
fn recovers_real_riven_signless_negatives_missing_dots_mr_typos_and_neighbor_bleed() {
    let mk_line = |text: &str, x: f64, y: f64| OcrLine {
        text: text.into(),
        distance_px: 0.0,
        min_x: x - 60.0,
        max_x: x + 60.0,
        min_y: y - 7.0,
        max_y: y + 7.0,
        center_x: x,
        center_y: y,
    };

    let weapons = vec![
        CachedRivenWeapon {
            id: "boar".into(),
            slug: "boar".into(),
            name: "Boar".into(),
            riven_type: Some("shotgun".into()),
            disposition: Some(1.4),
            req_mastery_rank: Some(2),
            thumb: None,
        },
        CachedRivenWeapon {
            id: "braton".into(),
            slug: "braton".into(),
            name: "Braton".into(),
            riven_type: Some("rifle".into()),
            disposition: Some(1.3),
            req_mastery_rank: Some(0),
            thumb: None,
        },
        CachedRivenWeapon {
            id: "torxica".into(),
            slug: "dual_coda_torxica".into(),
            name: "Dual Coda Torxica".into(),
            riven_type: Some("pistol".into()),
            disposition: Some(0.9),
            req_mastery_rank: Some(17),
            thumb: None,
        },
        CachedRivenWeapon {
            id: "phage".into(),
            slug: "phage".into(),
            name: "Phage".into(),
            riven_type: Some("shotgun".into()),
            disposition: Some(1.46),
            req_mastery_rank: Some(11),
            thumb: None,
        },
        CachedRivenWeapon {
            id: "stahlta".into(),
            slug: "stahlta".into(),
            name: "Stahlta".into(),
            riven_type: Some("rifle".into()),
            disposition: Some(1.0),
            req_mastery_rank: Some(10),
            thumb: None,
        },
        CachedRivenWeapon {
            id: "zenith".into(),
            slug: "zenith".into(),
            name: "Zenith".into(),
            riven_type: Some("rifle".into()),
            disposition: Some(1.1),
            req_mastery_rank: Some(10),
            thumb: None,
        },
    ];

    // 1. Boar Deci-satilox: signless negative `118.4% Slash` must be inferred as `-118.4% Slash` (3p1n)
    let ocr_boar1 = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Boar Deci-satilox", 395.0, 388.0),
            mk_line("+144.6% Multishot", 394.0, 409.0),
            mk_line("+103.5% Toxin", 394.0, 426.0),
            mk_line("+121.8% Status Duration", 394.0, 443.0),
            mk_line("118.4% Slash", 396.0, 459.0),
            mk_line("MR 13", 336.0, 487.0),
            mk_line("195", 452.0, 484.0),
        ],
        cursor_x: 395.0,
        cursor_y: 370.0,
    };
    let riv1 = parse_mod_card(&ocr_boar1, &weapons, &[], Some(395.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert_eq!(riv1.weapon_slug.as_deref(), Some("boar"));
    assert!(riv1
        .stats
        .iter()
        .any(|s| s.slug == "slash_damage" && !s.positive && s.value == Some(-118.4)));

    // 2. Dual Coda Torxica Cronican (2p1n): signless `67.3% Slash` -> `-67.3% Slash` & `MR T6` -> `MR 16`
    let ocr_torxica = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Dual Coda Torxica", 364.0, 270.0),
            mk_line("Cronican", 365.0, 293.0),
            mk_line("+168.3% Multishot", 362.0, 312.0),
            mk_line("+105.4% Fire Rate", 363.0, 329.0),
            mk_line("67.3% Slash", 364.0, 346.0),
            mk_line("MR T6", 304.0, 374.0),
            mk_line("383", 420.0, 370.0),
        ],
        cursor_x: 364.0,
        cursor_y: 260.0,
    };
    let riv2 = parse_mod_card(&ocr_torxica, &weapons, &[], Some(364.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert_eq!(riv2.weapon_slug.as_deref(), Some("dual_coda_torxica"));
    assert_eq!(riv2.mastery_rank, Some(16));
    assert_eq!(riv2.stats.iter().filter(|s| s.positive).count(), 2);
    assert!(riv2
        .stats
        .iter()
        .any(|s| s.slug == "slash_damage" && !s.positive && s.value == Some(-67.3)));

    // 3. Phage Visi-corican: `102.% Corosiv` recovers `+102.0% Corrosive`
    let ocr_phage = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Phage Visi-corican", 435.0, 236.0),
            mk_line("+197.7% Damage", 435.0, 256.0),
            mk_line("102.% Corosiv", 435.0, 272.0),
            mk_line("+134.7% Multishot", 435.0, 289.0),
            mk_line("-35.7% Zoom", 436.0, 306.0),
            mk_line("MR 9", 374.0, 335.0),
            mk_line("087", 494.0, 336.0),
        ],
        cursor_x: 435.0,
        cursor_y: 230.0,
    };
    let riv3 = parse_mod_card(&ocr_phage, &weapons, &[], Some(435.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert!(riv3
        .stats
        .iter()
        .any(|s| s.slug == "corrosive_damage" && s.positive && s.value == Some(102.0)));

    // 4. Stahlta Visi-acritin: signless+%less `108.1 Critical Damage` parsed as stat, not riven_name!
    let ocr_stahlta = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Stahlta Visiacritn", 412.0, 390.0),
            mk_line("108.1 Critical Damage", 412.0, 410.0),
            mk_line("+161.2% Damage", 411.0, 426.0),
            mk_line("+44.3% Magazine", 412.0, 444.0),
            mk_line("Capacity", 412.0, 462.0),
            mk_line("MR 8", 348.0, 491.0),
        ],
        cursor_x: 412.0,
        cursor_y: 380.0,
    };
    let riv4 = parse_mod_card(&ocr_stahlta, &weapons, &[], Some(412.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert_eq!(riv4.riven_name, "Visiacritn");
    assert!(riv4
        .stats
        .iter()
        .any(|s| s.slug == "critical_damage" && s.positive && s.value == Some(108.1)));

    // 5. Boar with neighbor bleed (`Braton C` at x:604) + missing decimal (`+1218% Status Duration`)
    let ocr_boar_bleed = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Braton C", 604.0, 392.0),
            mk_line("Boar Deci-satilox", 438.0, 411.0),
            mk_line("+144.6% Multishot", 438.0, 431.0),
            mk_line("+103.5% Toxi", 438.0, 448.0),
            mk_line("+1218% Status Duration", 441.0, 466.0),
            mk_line("-118.4% Slash", 439.0, 482.0),
            mk_line("Bronco Sati", 594.0, 493.0),
            mk_line("MR 13", 378.0, 509.0),
            mk_line("195", 496.0, 510.0),
        ],
        cursor_x: 438.0,
        cursor_y: 390.0,
    };
    let riv5 = parse_mod_card(&ocr_boar_bleed, &weapons, &[], Some(480.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert_eq!(riv5.weapon_slug.as_deref(), Some("boar"));
    assert_eq!(riv5.riven_name, "Deci-satilox");
    assert!(riv5
        .stats
        .iter()
        .any(|s| s.slug == "status_duration" && s.value == Some(121.8)));

    // 6. Zenith Acri-enican: `5. Critical Damage` must not pollute `riven_name`
    let ocr_zenith = OcrResult {
        raw_text: String::new(),
        lines: vec![
            mk_line("Zenith Acri-enica", 380.0, 380.0),
            mk_line("5. Critical Damage", 380.0, 401.0),
            mk_line("+95.7% Multishot", 381.0, 418.0),
            mk_line("+251.2% Weak Point", 382.0, 436.0),
            mk_line("Damage", 382.0, 454.0),
            mk_line("MR 15", 324.0, 498.0),
            mk_line("38", 444.0, 494.0),
        ],
        cursor_x: 380.0,
        cursor_y: 370.0,
    };
    let riv6 = parse_mod_card(&ocr_zenith, &weapons, &[], Some(380.0), true)
        .unwrap()
        .riven
        .unwrap();
    assert_eq!(riv6.weapon_slug.as_deref(), Some("zenith"));
    assert_eq!(riv6.riven_name, "Acri-enica");
    assert!(riv6.stats.iter().any(|s| s.slug == "critical_damage" && s.positive));
}
