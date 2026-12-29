use std::process::Command;

use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::ScheduleParseResponse;
use crate::schedule_parser::image_ocr::parse_image_bytes;
use crate::schedule_parser::text_parser::parse_schedule_text;

/// Extracts schedules from PDF files using `pdftotext -layout` first (which preserves
/// 2D university portal columns), automatically falling back to `pdftoppm` + Tesseract
/// OCR when the PDF is a scanned image without selectable text.
pub fn parse_pdf_bytes(bytes: &[u8]) -> AppResult<ScheduleParseResponse> {
    let id = Uuid::new_v4();
    let pdf_path = std::env::temp_dir().join(format!("ateneo_pdf_{id}.pdf"));
    std::fs::write(&pdf_path, bytes)
        .map_err(|e| AppError::Internal(format!("No se pudo escribir PDF temporal: {e}")))?;

    let text_out = Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf_path)
        .arg("-")
        .output();

    if let Ok(out) = text_out {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            if text.trim().len() >= 40 {
                let parsed = parse_schedule_text(&text, "pdf_layout");
                if !parsed.blocks.is_empty() {
                    let _ = std::fs::remove_file(&pdf_path);
                    return Ok(parsed);
                }
            }
        }
    }

    // Fallback: rasterize first page to PNG and run 2D OCR
    let png_prefix = std::env::temp_dir().join(format!("ateneo_pdf_page_{id}"));
    let ppm_status = Command::new("pdftoppm")
        .args(["-png", "-r", "220", "-f", "1", "-l", "1"])
        .arg(&pdf_path)
        .arg(&png_prefix)
        .output();

    let _ = std::fs::remove_file(&pdf_path);

    if let Ok(out) = ppm_status {
        if out.status.success() {
            let page1 = std::env::temp_dir().join(format!("ateneo_pdf_page_{id}-1.png"));
            let page1_alt = std::env::temp_dir().join(format!("ateneo_pdf_page_{id}-01.png"));
            let img_path = if page1.exists() { page1 } else { page1_alt };
            if img_path.exists() {
                let img_bytes = std::fs::read(&img_path).map_err(|e| {
                    AppError::Internal(format!("No se pudo leer página PDF rasterizada: {e}"))
                })?;
                let _ = std::fs::remove_file(&img_path);
                let mut res = parse_image_bytes(&img_bytes, "pdf_page.png")?;
                res.source_format = "pdf_ocr_fallback".into();
                return Ok(res);
            }
        }
    }

    Err(AppError::BadRequest(
        "No se pudo extraer contenido del PDF. Verifica que no esté cifrado o dañado.".into(),
    ))
}
