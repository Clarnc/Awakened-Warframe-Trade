pub mod card_detector;
pub mod config;
pub mod mod_parser;
pub mod paddle_ocr;
pub mod preprocess;
pub mod rank_reader;
pub mod riven_parser;
pub mod stat_parser;
pub mod untradable;

pub use card_detector::{
    crop_frame_to_rect, detect_hovered_mod_box, detect_inventory_tooltip_box, DetectedModBox,
};
pub use config::{OcrConfig, WarframeFontSpec, WARFRAME_FONTS};
pub use mod_parser::{parse_mod_card, ParsedModCard, ParsedStat, PixelRect};
pub use paddle_ocr::{PaddleOcrManager, PaddleOcrStatus};
pub use preprocess::{isolate_riven_purple_text, preprocess_for_ocr, upscale_rgb};
pub use rank_reader::{detect_rank_from_pips, detect_riven_rank_from_desc_box};
pub use riven_parser::{decode_riven_name, parse_riven_card, ParsedRiven, RivenDetectedStat};
pub use untradable::match_untradable_card;
