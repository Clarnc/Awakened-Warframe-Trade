//! Fast local PaddleOCR (PP-OCRv5 English Mobile) engine powered by Microsoft ONNX Runtime (`ort`).
//!
//! Uses `paddle-ocr-rs` (`OcrLite`) with prebuilt C++ ONNX Runtime SIMD execution and
//! RapidAI's compact PP-OCRv5 English Mobile models (~14 MB total):
//! - Detection: `ch_PP-OCRv5_mobile_det.onnx` (~4.7 MB)
//! - Angle Cls: `ch_ppocr_mobile_v2.0_cls_infer.onnx` (~1.4 MB; skipped at runtime via `do_angle=false`)
//! - Recognition: `en_PP-OCRv5_rec_mobile_infer.onnx` (~7.6 MB, 97 English/numeric/symbol classes)
//! - CTC Dictionary: `ppocrv5_en_dict_ctc.txt` (normalized with index-0 `#` blank + trailing space)

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use image::{ImageBuffer, Rgb};
use paddle_ocr_rs::ocr_lite::OcrLite;

use crate::platform::{CapturedFrame, OcrLine, OcrResult};

const DET_FILENAME: &str = "ch_PP-OCRv5_mobile_det.onnx";
const CLS_FILENAME: &str = "ch_ppocr_mobile_v2.0_cls_infer.onnx";
const REC_FILENAME: &str = "en_PP-OCRv5_rec_mobile_infer.onnx";
const DICT_FILENAME: &str = "ppocrv5_en_dict_ctc.txt";

const DET_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/onnx/PP-OCRv5/det/ch_PP-OCRv5_mobile_det.onnx";
const CLS_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/onnx/PP-OCRv4/cls/ch_ppocr_mobile_v2.0_cls_infer.onnx";
const REC_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/onnx/PP-OCRv5/rec/en_PP-OCRv5_rec_mobile_infer.onnx";
const DICT_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/paddle/PP-OCRv5/rec/en_PP-OCRv5_rec_mobile_infer/ppocrv5_en_dict.txt";

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaddleOcrStatus {
    pub installed: bool,
    pub downloading: bool,
    pub models_dir: String,
}

pub struct PaddleOcrManager {
    models_dir: PathBuf,
    engine: Mutex<Option<OcrLite>>,
    downloading: AtomicBool,
    download_lock: tokio::sync::Mutex<()>,
}

impl PaddleOcrManager {
    pub fn new(models_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&models_dir);
        Self {
            models_dir,
            engine: Mutex::new(None),
            downloading: AtomicBool::new(false),
            download_lock: tokio::sync::Mutex::new(()),
        }
    }

    pub fn det_path(&self) -> PathBuf {
        self.models_dir.join(DET_FILENAME)
    }

    pub fn cls_path(&self) -> PathBuf {
        self.models_dir.join(CLS_FILENAME)
    }

    pub fn rec_path(&self) -> PathBuf {
        self.models_dir.join(REC_FILENAME)
    }

    pub fn dict_path(&self) -> PathBuf {
        self.models_dir.join(DICT_FILENAME)
    }

    pub fn models_installed(&self) -> bool {
        let ok_file = |p: PathBuf, min_bytes: u64| {
            std::fs::metadata(p)
                .map(|m| m.is_file() && m.len() >= min_bytes)
                .unwrap_or(false)
        };
        ok_file(self.det_path(), 100_000)
            && ok_file(self.cls_path(), 50_000)
            && ok_file(self.rec_path(), 100_000)
            && ok_file(self.dict_path(), 100)
    }

    pub fn status(&self) -> PaddleOcrStatus {
        PaddleOcrStatus {
            installed: self.models_installed(),
            downloading: self.downloading.load(Ordering::SeqCst),
            models_dir: self.models_dir.to_string_lossy().into_owned(),
        }
    }

    /// Formats a raw PaddleOCR dictionary file into the exact CTC key layout expected by
    /// `paddle-ocr-rs`'s `read_keys_from_file`: index 0 = `#` (CTC blank), 1..=N = chars,
    /// last entry = `" "` (space).
    pub fn format_ctc_dict(raw: &str) -> String {
        let mut lines: Vec<&str> = Vec::new();
        lines.push("#");
        for l in raw.lines() {
            let trimmed = l.trim_end_matches('\r');
            if !trimmed.is_empty() {
                lines.push(trimmed);
            }
        }
        lines.push(" ");
        lines.join("\n")
    }

    /// Downloads the PP-OCRv5 English Mobile ONNX models + CTC dictionary into `<app_data_dir>/paddle_models/`.
    /// Safe to call concurrently: serialized via an internal async mutex and skips if already installed.
    pub async fn download_models(&self) -> Result<PaddleOcrStatus, String> {
        let _dl_guard = self.download_lock.lock().await;
        if self.models_installed() {
            return Ok(self.status());
        }

        self.downloading.store(true, Ordering::SeqCst);
        let result = self.download_models_inner().await;
        self.downloading.store(false, Ordering::SeqCst);
        result
    }

    async fn download_models_inner(&self) -> Result<PaddleOcrStatus, String> {
        std::fs::create_dir_all(&self.models_dir)
            .map_err(|e| format!("Failed to create paddle_models dir: {e}"))?;

        let client = reqwest::Client::builder()
            .user_agent("AwakenedWarframeTrade/0.1.0")
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| format!("HTTP client init failed: {e}"))?;

        let downloads = [
            (DET_URL, self.det_path(), false),
            (CLS_URL, self.cls_path(), false),
            (REC_URL, self.rec_path(), false),
            (DICT_URL, self.dict_path(), true),
        ];

        for (url, dest, is_dict) in downloads {
            let resp = client
                .get(url)
                .send()
                .await
                .map_err(|e| format!("Failed downloading {url}: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!(
                    "Model server returned HTTP {} for {url}",
                    resp.status()
                ));
            }
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("Failed reading bytes from {url}: {e}"))?;

            let tmp_path = dest.with_extension("tmp");
            if is_dict {
                let raw_text = String::from_utf8_lossy(&bytes);
                let ctc_text = Self::format_ctc_dict(&raw_text);
                std::fs::write(&tmp_path, ctc_text.as_bytes())
                    .map_err(|e| format!("Failed writing dict temp file: {e}"))?;
            } else {
                std::fs::write(&tmp_path, &bytes)
                    .map_err(|e| format!("Failed writing model temp file: {e}"))?;
            }
            std::fs::rename(&tmp_path, &dest)
                .map_err(|e| format!("Failed finalizing {}: {e}", dest.display()))?;
        }

        // Clear any stale engine instance so next call loads the fresh ONNX models
        if let Ok(mut guard) = self.engine.lock() {
            *guard = None;
        }

        Ok(self.status())
    }

    /// Pre-loads the ONNX Runtime sessions in the background so the very first hotkey scan
    /// avoids a 600–1500ms cold-start delay on Windows 10/11.
    pub fn warmup(&self) -> Result<(), String> {
        if !self.models_installed() {
            return Ok(());
        }
        let mut guard = match self.engine.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                let mut g = poisoned.into_inner();
                *g = None;
                g
            }
        };
        if guard.is_none() {
            let mut ocr = OcrLite::new();
            let det = self.det_path().to_string_lossy().into_owned();
            let cls = self.cls_path().to_string_lossy().into_owned();
            let rec = self.rec_path().to_string_lossy().into_owned();
            let dict = self.dict_path().to_string_lossy().into_owned();
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 4))
                .unwrap_or(4);
            ocr.init_models_with_dict(&det, &cls, &rec, &dict, threads)
                .map_err(|e| format!("Failed to warm up PaddleOCR ONNX sessions: {e}"))?;
            *guard = Some(ocr);
        }
        Ok(())
    }

    /// Runs PP-OCRv5 detection + English CRNN recognition directly on an in-memory `CapturedFrame`.
    pub fn recognize(&self, frame: &CapturedFrame) -> Result<OcrResult, String> {
        self.recognize_with_max_side(frame, 1024)
    }

    /// Runs PP-OCRv5 with a configurable `max_side_limit` (e.g. `1600` for wide multi-card
    /// Relic Reward banners so small 14px Prime part names are not downscaled below detection size).
    pub fn recognize_with_max_side(
        &self,
        frame: &CapturedFrame,
        max_side_limit: u32,
    ) -> Result<OcrResult, String> {
        if !self.models_installed() {
            return Err("PaddleOCR models are not downloaded yet".into());
        }

        let w = frame.width;
        let h = frame.height;
        if w == 0 || h == 0 || frame.rgba.len() < (w * h * 4) as usize {
            return Err("Invalid frame buffer for PaddleOCR".into());
        }

        // Convert RGBA8 -> tight RGB8 ImageBuffer in memory (zero disk I/O)
        let mut rgb_bytes = Vec::with_capacity((w * h * 3) as usize);
        for px in frame.rgba.chunks_exact(4) {
            rgb_bytes.push(px[0]);
            rgb_bytes.push(px[1]);
            rgb_bytes.push(px[2]);
        }
        let rgb_img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_raw(w, h, rgb_bytes)
            .ok_or_else(|| "Failed to construct RGB buffer for PaddleOCR".to_string())?;

        // Self-heal if a prior inference ever panicked and poisoned the engine mutex
        let mut guard = match self.engine.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                tracing::warn!("Recovering PaddleOCR engine after mutex poison");
                let mut g = poisoned.into_inner();
                *g = None;
                g
            }
        };

        if guard.is_none() {
            let mut ocr = OcrLite::new();
            let det = self.det_path().to_string_lossy().into_owned();
            let cls = self.cls_path().to_string_lossy().into_owned();
            let rec = self.rec_path().to_string_lossy().into_owned();
            let dict = self.dict_path().to_string_lossy().into_owned();
            // Cap intra-op threads at 2..=4 so ONNX Runtime never spin-waits against Warframe
            // on 4-6 core Windows 10 CPUs.
            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 4))
                .unwrap_or(4);

            ocr.init_models_with_dict(&det, &cls, &rec, &dict, threads)
                .map_err(|e| format!("Failed to initialize PaddleOCR ONNX sessions: {e}"))?;
            *guard = Some(ocr);
        }

        let ocr = guard.as_mut().expect("OcrLite initialized above");

        // Slightly wider `unclip_ratio` (1.80) expands horizontal DBNet text bounds by ~3-4px
        // so thin leading `-`, `+`, `9`, and trailing `%` glyphs on Riven stats are not clipped;
        // `do_angle = false` skips unnecessary 180-degree angle classification for lower latency.
        let max_side = w.max(h).clamp(480, max_side_limit.max(480));
        let res = ocr
            .detect(&rgb_img, 16, max_side, 0.38, 0.25, 1.80, false, false)
            .map_err(|e| format!("PaddleOCR inference failed: {e}"))?;

        let mut lines: Vec<OcrLine> = Vec::with_capacity(res.text_blocks.len());
        let mut raw_parts: Vec<String> = Vec::with_capacity(res.text_blocks.len());

        for blk in res.text_blocks {
            let text = blk.text.trim().to_string();
            if text.is_empty() || blk.box_points.is_empty() {
                continue;
            }
            if !blk.text_score.is_nan() && blk.text_score < 0.35 {
                continue;
            }

            let mut min_x = f64::MAX;
            let mut max_x = f64::MIN;
            let mut min_y = f64::MAX;
            let mut max_y = f64::MIN;
            for pt in &blk.box_points {
                let x = (pt.x as f64).clamp(0.0, w as f64);
                let y = (pt.y as f64).clamp(0.0, h as f64);
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }

            let center_x = (min_x + max_x) * 0.5;
            let center_y = (min_y + max_y) * 0.5;
            let clamped_x = frame.cursor_x.clamp(min_x, max_x);
            let clamped_y = frame.cursor_y.clamp(min_y, max_y);
            let distance_px = (frame.cursor_x - clamped_x).hypot(frame.cursor_y - clamped_y);

            raw_parts.push(text.clone());
            lines.push(OcrLine {
                text,
                distance_px,
                min_x,
                max_x,
                min_y,
                max_y,
                center_x,
                center_y,
            });
        }

        // Sort top-to-bottom, left-to-right for deterministic mod card parsing
        lines.sort_by(|a, b| {
            let y_diff = a.center_y - b.center_y;
            if y_diff.abs() <= 8.0 {
                a.center_x
                    .partial_cmp(&b.center_x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.center_y
                    .partial_cmp(&b.center_y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        });

        Ok(OcrResult {
            raw_text: raw_parts.join("\n"),
            lines,
            cursor_x: frame.cursor_x,
            cursor_y: frame.cursor_y,
        })
    }
}
