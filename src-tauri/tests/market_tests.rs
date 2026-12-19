use awakened_warframe_trade_lib::market::client::summarize_item_sales;
use awakened_warframe_trade_lib::market::{
    UpdateOrderRequest, V1ClosedStatsBuckets, V1StatPoint,
};
use chrono::{DateTime, Utc};

#[test]
fn filters_sales_summary_by_mod_rank_and_falls_back_period_avg() {
    let now = DateTime::parse_from_rfc3339("2026-12-01T20:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let closed = V1ClosedStatsBuckets {
        hours_48: vec![
            V1StatPoint {
                datetime: "2026-12-01T18:00:00Z".into(),
                volume: 10,
                avg_price: Some(25.0),
                moving_avg: Some(24.5),
                median: Some(25.0),
                mod_rank: Some(0),
            },
            V1StatPoint {
                datetime: "2026-12-01T18:00:00Z".into(),
                volume: 2,
                avg_price: Some(180.0),
                moving_avg: Some(176.0),
                median: Some(180.0),
                mod_rank: Some(10),
            },
        ],
        days_90: vec![
            V1StatPoint {
                datetime: "2026-11-29T00:00:00Z".into(),
                volume: 40,
                avg_price: Some(24.0),
                moving_avg: Some(24.0),
                median: Some(24.0),
                mod_rank: Some(0),
            },
            V1StatPoint {
                datetime: "2026-11-29T00:00:00Z".into(),
                volume: 5,
                avg_price: Some(175.0),
                moving_avg: Some(174.0),
                median: Some(175.0),
                mod_rank: Some(10),
            },
            V1StatPoint {
                datetime: "2026-11-15T00:00:00Z".into(),
                volume: 8,
                avg_price: Some(170.0),
                moving_avg: Some(170.0),
                median: Some(170.0),
                mod_rank: Some(10),
            },
        ],
    };

    let all = summarize_item_sales(&closed, now, None);
    assert_eq!(all.sold_today, 12);
    assert_eq!(all.sold_week, 45);
    assert_eq!(all.sold_month, 53);
    assert_eq!(all.mod_rank, None);

    let r10 = summarize_item_sales(&closed, now, Some(10));
    assert_eq!(r10.sold_today, 2);
    assert_eq!(r10.sold_week, 5);
    assert_eq!(r10.sold_month, 13);
    assert_eq!(r10.avg_price_24h, Some(180.0));
    assert_eq!(r10.avg_price_period.as_deref(), Some("24h"));
    assert_eq!(r10.mod_rank, Some(10));
}

#[test]
fn update_order_request_omits_unset_fields_and_uses_camel_case() {
    let req = UpdateOrderRequest {
        platinum: Some(45),
        quantity: Some(2),
        rank: None,
        per_trade: Some(1),
        visible: Some(false),
    };
    let v = serde_json::to_value(&req).unwrap();
    assert_eq!(v["platinum"], 45);
    assert_eq!(v["quantity"], 2);
    assert_eq!(v["perTrade"], 1);
    assert_eq!(v["visible"], false);
    assert!(v.get("rank").is_none());
}
