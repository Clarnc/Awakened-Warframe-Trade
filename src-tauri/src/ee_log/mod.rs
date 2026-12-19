pub mod parser;
pub mod trade;
pub mod watcher;

pub use parser::{
    compute_desired_wfm_status, merge_location_update, parse_ee_log_line, EeLogEvent,
    GameLocationKind, GamePresenceState, IngameWhisperEvent,
};
pub use trade::{parse_trade_item_line, ParsedEeTrade, ParsedTradeItem, TradeLogParser};
pub use watcher::{
    drain_complete_lines, line_might_be_relevant, send_native_trade_notification,
    send_native_whisper_notification, spawn_ee_log_watcher,
};
