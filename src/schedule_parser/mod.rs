pub mod ics_parser;
pub mod image_ocr;
pub mod pdf_parser;
pub mod spreadsheet;
pub mod text_parser;

use std::collections::{BTreeSet, HashMap};

use crate::db::normalize_key;
use crate::error::AppResult;
use crate::models::{
    parse_hhmm_to_minutes, pick_course_color, weekday_name_es, ParsedScheduleCandidate,
    ScheduleParseResponse, ScheduleParseStats,
};

pub fn parse_uploaded_schedule(
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> AppResult<ScheduleParseResponse> {
    let lower_name = filename.to_lowercase();
    let lower_ct = content_type.to_lowercase();

    let mut resp = if lower_name.ends_with(".ics") || lower_ct.contains("text/calendar") {
        let text = String::from_utf8_lossy(bytes);
        ics_parser::parse_ics_schedule(&text)
    } else if lower_name.ends_with(".xlsx")
        || lower_name.ends_with(".xls")
        || lower_name.ends_with(".ods")
        || lower_ct.contains("spreadsheet")
        || lower_ct.contains("excel")
    {
        spreadsheet::parse_excel_bytes(bytes)?
    } else if lower_name.ends_with(".csv") || lower_name.ends_with(".tsv") || lower_ct.contains("csv") {
        let text = String::from_utf8_lossy(bytes);
        spreadsheet::parse_csv_text(&text)
    } else if lower_name.ends_with(".pdf")
        || lower_ct.contains("pdf")
        || bytes.starts_with(b"%PDF")
    {
        pdf_parser::parse_pdf_bytes(bytes)?
    } else if lower_name.ends_with(".png")
        || lower_name.ends_with(".jpg")
        || lower_name.ends_with(".jpeg")
        || lower_name.ends_with(".webp")
        || lower_name.ends_with(".bmp")
        || lower_name.ends_with(".tif")
        || lower_name.ends_with(".tiff")
        || lower_ct.starts_with("image/")
        || is_image_magic(bytes)
    {
        image_ocr::parse_image_bytes(bytes, filename)?
    } else {
        let text = String::from_utf8_lossy(bytes);
        text_parser::parse_schedule_text(&text, "text")
    };

    finalize_candidates(&mut resp);
    Ok(resp)
}

pub fn parse_raw_schedule_text(text: &str) -> ScheduleParseResponse {
    let mut resp = if text.contains("BEGIN:VCALENDAR") || text.contains("BEGIN:VEVENT") {
        ics_parser::parse_ics_schedule(text)
    } else {
        text_parser::parse_schedule_text(text, "pasted_text")
    };
    finalize_candidates(&mut resp);
    resp
}

fn is_image_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) // PNG
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) // JPEG
        || bytes.starts_with(b"RIFF") // WEBP
        || bytes.starts_with(b"BM") // BMP
}

pub fn finalize_candidates(resp: &mut ScheduleParseResponse) {
    // 1. Clean invalid slots & deduplicate exact duplicates
    let mut seen = BTreeSet::new();
    let mut clean: Vec<ParsedScheduleCandidate> = Vec::new();
    let mut subject_colors: HashMap<String, String> = HashMap::new();

    for mut b in resp.blocks.drain(..) {
        if !(1..=7).contains(&b.day_of_week) {
            continue;
        }
        let Some(s) = parse_hhmm_to_minutes(&b.start_time) else {
            continue;
        };
        let Some(e) = parse_hhmm_to_minutes(&b.end_time) else {
            continue;
        };
        if e <= s {
            continue;
        }
        b.title = b.title.trim().to_string();
        if b.title.len() < 2 {
            continue;
        }
        b.day_name = weekday_name_es(b.day_of_week).to_string();

        let key = format!(
            "{}|{}|{}|{}",
            b.day_of_week,
            b.start_time,
            b.end_time,
            normalize_key(&b.title)
        );
        if !seen.insert(key) {
            continue;
        }

        let subj_key = normalize_key(&b.title);
        let color = subject_colors
            .entry(subj_key)
            .or_insert_with(|| pick_course_color(&b.title))
            .clone();
        b.color = color;
        clean.push(b);
    }

    // Sort by day then start_time
    clean.sort_by(|a, b| {
        a.day_of_week
            .cmp(&b.day_of_week)
            .then_with(|| a.start_time.cmp(&b.start_time))
    });

    // 2. Detect internal overlaps / conflicts
    let mut conflict_count = 0usize;
    for i in 0..clean.len() {
        for j in (i + 1)..clean.len() {
            if clean[i].day_of_week != clean[j].day_of_week {
                continue;
            }
            if let (Some(s1), Some(e1), Some(s2), Some(e2)) = (
                parse_hhmm_to_minutes(&clean[i].start_time),
                parse_hhmm_to_minutes(&clean[i].end_time),
                parse_hhmm_to_minutes(&clean[j].start_time),
                parse_hhmm_to_minutes(&clean[j].end_time),
            ) {
                if s1 < e2 && s2 < e1 {
                    let msg_i = format!(
                        "Se cruza con {} ({}–{})",
                        clean[j].title, clean[j].start_time, clean[j].end_time
                    );
                    let msg_j = format!(
                        "Se cruza con {} ({}–{})",
                        clean[i].title, clean[i].start_time, clean[i].end_time
                    );
                    clean[i].conflict_warning = Some(msg_i);
                    clean[j].conflict_warning = Some(msg_j);
                    conflict_count += 1;
                }
            }
        }
    }

    // 3. Stats
    let mut unique_subjects = BTreeSet::new();
    let mut days = BTreeSet::new();
    let mut total_mins: i64 = 0;
    let mut conf_sum: f32 = 0.0;

    for b in &clean {
        unique_subjects.insert(normalize_key(&b.title));
        days.insert(b.day_of_week);
        if let (Some(s), Some(e)) = (
            parse_hhmm_to_minutes(&b.start_time),
            parse_hhmm_to_minutes(&b.end_time),
        ) {
            total_mins += (e - s) as i64;
        }
        conf_sum += b.confidence;
    }

    let total_blocks = clean.len();
    let avg_confidence = if total_blocks > 0 {
        ((conf_sum / total_blocks as f32) * 100.0).round() / 100.0
    } else {
        0.0
    };

    resp.detected_days = days
        .into_iter()
        .map(|d| weekday_name_es(d).to_string())
        .collect();
    resp.stats = ScheduleParseStats {
        total_blocks,
        unique_subjects: unique_subjects.len(),
        total_weekly_hours: ((total_mins as f64 / 60.0) * 10.0).round() / 10.0,
        avg_confidence,
        conflict_count,
    };
    resp.blocks = clean;
}
