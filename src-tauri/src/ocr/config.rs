use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WarframeFontSpec {
    pub game_path: &'static str,
    pub family: &'static str,
    pub is_sdf: bool,
    pub is_condensed: bool,
    pub notes: &'static str,
}

/// Complete Warframe UI font manifest used across mod cards, Riven headers, tooltips, and CJK UI.
pub const WARFRAME_FONTS: &[WarframeFontSpec] = &[
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/RobotoRegularSDF",
        family: "Roboto Regular",
        is_sdf: true,
        is_condensed: false,
        notes: "Primary mod descriptions & body text",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/RobotoBoldSDF",
        family: "Roboto Bold",
        is_sdf: true,
        is_condensed: false,
        notes: "Bold headers & numeric highlights",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/Flareserif821BTSDF",
        family: "Flareserif 821 BT",
        is_sdf: true,
        is_condensed: false,
        notes: "Prime / Orokin stylized serif titles",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/AileronsTitleSDF",
        family: "Ailerons",
        is_sdf: true,
        is_condensed: false,
        notes: "Large display headers",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/RobotoCondensedSDF",
        family: "Roboto Condensed",
        is_sdf: true,
        is_condensed: true,
        notes: "Mod card titles, Riven names & compact labels",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/NotoSansInputFieldSDF",
        family: "Noto Sans",
        is_sdf: true,
        is_condensed: false,
        notes: "Search & input fields",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/NotoSansFixedSize",
        family: "Noto Sans (Fixed)",
        is_sdf: false,
        is_condensed: false,
        notes: "Fixed-size UI labels",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/ImbueRegularSDF",
        family: "Imbue Regular",
        is_sdf: true,
        is_condensed: true,
        notes: "Tall condensed serif titles",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/ImbueBoldSDF",
        family: "Imbue Bold",
        is_sdf: true,
        is_condensed: true,
        notes: "Bold tall condensed serif titles",
    },
    WarframeFontSpec {
        game_path: "/Lotus/Menus/Fonts/RobotoCondensedItalicSDF",
        family: "Roboto Condensed Italic",
        is_sdf: true,
        is_condensed: true,
        notes: "Italicized mod flavor / secondary text",
    },
    WarframeFontSpec {
        game_path: "/EE/Menus/Fonts/CORBEL.ttf",
        family: "Corbel",
        is_sdf: false,
        is_condensed: false,
        notes: "Legacy EE UI font",
    },
    WarframeFontSpec {
        game_path: "/EE/Menus/Fonts/DF-ReiSho-W6003.ttf",
        family: "DF-ReiSho-W6003",
        is_sdf: false,
        is_condensed: false,
        notes: "CJK stylized font",
    },
    WarframeFontSpec {
        game_path: "/EE/Menus/Fonts/DFP-KaKouGothic-W5.ttf",
        family: "DFP-KaKouGothic-W5",
        is_sdf: false,
        is_condensed: false,
        notes: "CJK gothic UI font",
    },
];

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrConfig {
    /// Horizontal upscale factor for fallback condensed SDF preprocessing.
    pub scale_x: f64,
    /// Vertical upscale factor for fallback condensed SDF preprocessing.
    pub scale_y: f64,
    /// Minimum luminance for SDF bright-text isolation.
    pub sdf_lum_min: f32,
    /// Full-ink luminance for SDF bright-text isolation.
    pub sdf_lum_max: f32,
    /// Active OCR backend description.
    pub engine_name: String,
    /// When enabled, draws a click-through visual debug border showing the exact OCR capture
    /// rectangle, cursor crosshair, and detected mod description box when the overlay pops up.
    pub debug_capture_border: bool,
    /// Optional custom Tesseract `tessdata` directory containing `warframe.traineddata`.
    pub custom_tessdata_dir: Option<String>,
    pub has_custom_traineddata: bool,
    pub fonts: Vec<WarframeFontSpec>,
}

impl OcrConfig {
    pub fn warframe_default(tessdata_dir: Option<PathBuf>, debug_capture_border: bool) -> Self {
        let has_custom = tessdata_dir
            .as_ref()
            .map(|d| d.join("warframe.traineddata").exists())
            .unwrap_or(false);

        let engine_name = "PaddleOCR (PP-OCRv5 ONNX) + Mod Box Detector".to_string();

        Self {
            scale_x: 2.35,
            scale_y: 2.0,
            sdf_lum_min: 105.0,
            sdf_lum_max: 192.0,
            engine_name,
            debug_capture_border,
            custom_tessdata_dir: tessdata_dir.map(|p| p.to_string_lossy().into_owned()),
            has_custom_traineddata: has_custom,
            fonts: WARFRAME_FONTS.to_vec(),
        }
    }
}
