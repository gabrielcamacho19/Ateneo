use chrono::{Datelike, NaiveDate, NaiveDateTime};

use crate::models::{
    pick_course_color, weekday_name_es, ParsedScheduleCandidate, ScheduleParseResponse,
    ScheduleParseStats,
};
use crate::schedule_parser::text_parser::detect_block_type;

/// Parses RFC 5545 .ics calendar files into recurring weekly schedule candidates,
/// supporting folded lines, `BYDAY` RRULEs, DTSTART/DTEND, SUMMARY, and LOCATION.
pub fn parse_ics_schedule(ics: &str) -> ScheduleParseResponse {
    // Unfold RFC 5545 folded lines (CRLF + space/tab)
    let unfolded = ics
        .replace("\r\n ", "")
        .replace("\r\n\t", "")
        .replace("\n ", "")
        .replace("\n\t", "");

    let mut blocks = Vec::new();
    let mut in_event = false;
    let mut summary = String::new();
    let mut location = String::new();
    let mut dtstart = String::new();
    let mut dtend = String::new();
    let mut rrule = String::new();

    for raw_line in unfolded.lines() {
        let line = raw_line.trim();
        if line == "BEGIN:VEVENT" {
            in_event = true;
            summary.clear();
            location.clear();
            dtstart.clear();
            dtend.clear();
            rrule.clear();
            continue;
        }
        if line == "END:VEVENT" && in_event {
            in_event = false;
            if let (Some((start_date, st)), Some((_, et))) =
                (parse_ics_datetime(&dtstart), parse_ics_datetime(&dtend))
            {
                let mut days = parse_rrule_byday(&rrule);
                if days.is_empty() {
                    days.push(start_date.weekday().number_from_monday() as u8);
                }
                let title = unescape_ics(&summary);
                let room = unescape_ics(&location);
                if !title.is_empty() {
                    for day in days {
                        blocks.push(ParsedScheduleCandidate {
                            title: title.clone(),
                            course_code: String::new(),
                            day_of_week: day,
                            day_name: weekday_name_es(day).into(),
                            start_time: st.clone(),
                            end_time: et.clone(),
                            room: room.clone(),
                            professor: String::new(),
                            block_type: detect_block_type(&title),
                            color: pick_course_color(&title),
                            confidence: 0.99,
                            source_snippet: format!("{title} ({st}–{et})"),
                            conflict_warning: None,
                        });
                    }
                }
            }
            continue;
        }
        if !in_event {
            continue;
        }

        if let Some((key, val)) = line.split_once(':') {
            let prop = key.split(';').next().unwrap_or(key).to_uppercase();
            match prop.as_str() {
                "SUMMARY" => summary = val.to_string(),
                "LOCATION" => location = val.to_string(),
                "DTSTART" => dtstart = val.to_string(),
                "DTEND" => dtend = val.to_string(),
                "RRULE" => rrule = val.to_string(),
                _ => {}
            }
        }
    }

    let warnings = if blocks.is_empty() {
        vec!["No se encontraron eventos VEVENT con hora válida en el archivo .ics.".into()]
    } else {
        Vec::new()
    };

    ScheduleParseResponse {
        source_format: "icalendar_ics".into(),
        raw_text_preview: ics.chars().take(1200).collect(),
        blocks,
        warnings,
        detected_days: Vec::new(),
        stats: ScheduleParseStats {
            total_blocks: 0,
            unique_subjects: 0,
            total_weekly_hours: 0.0,
            avg_confidence: 0.0,
            conflict_count: 0,
        },
    }
}

fn parse_ics_datetime(raw: &str) -> Option<(NaiveDate, String)> {
    let clean = raw.trim().trim_end_matches('Z');
    if let Ok(dt) = NaiveDateTime::parse_from_str(clean, "%Y%m%dT%H%M%S") {
        return Some((dt.date(), dt.format("%H:%M").to_string()));
    }
    if let Ok(d) = NaiveDate::parse_from_str(clean, "%Y%m%d") {
        return Some((d, "08:00".into()));
    }
    None
}

fn parse_rrule_byday(rrule: &str) -> Vec<u8> {
    let mut days = Vec::new();
    for part in rrule.split(';') {
        if let Some(val) = part.strip_prefix("BYDAY=") {
            for tok in val.split(',') {
                let d = match tok.trim() {
                    "MO" => Some(1),
                    "TU" => Some(2),
                    "WE" => Some(3),
                    "TH" => Some(4),
                    "FR" => Some(5),
                    "SA" => Some(6),
                    "SU" => Some(7),
                    _ => None,
                };
                if let Some(day) = d {
                    if !days.contains(&day) {
                        days.push(day);
                    }
                }
            }
        }
    }
    days
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\n", " ")
        .replace("\\\\", "\\")
        .trim()
        .to_string()
}
