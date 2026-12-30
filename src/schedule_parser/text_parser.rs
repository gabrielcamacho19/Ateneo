use regex::Regex;

use crate::db::normalize_key;
use crate::models::{
    pick_course_color, weekday_name_es, ParsedScheduleCandidate, ScheduleParseResponse,
    ScheduleParseStats,
};

pub fn parse_day_token(token: &str) -> Option<u8> {
    let clean = normalize_key(token)
        .trim_matches(|c: char| !c.is_alphabetic())
        .to_string();
    match clean.as_str() {
        "lunes" | "lun" | "lu" | "monday" | "mon" | "mo" => Some(1),
        "martes" | "mar" | "ma" | "tuesday" | "tue" | "tu" => Some(2),
        "miercoles" | "mie" | "mi" | "wednesday" | "wed" | "we" => Some(3),
        "jueves" | "jue" | "ju" | "thursday" | "thu" | "th" => Some(4),
        "viernes" | "vie" | "vi" | "friday" | "fri" | "fr" => Some(5),
        "sabado" | "sabados" | "sab" | "sa" | "saturday" | "sat" => Some(6),
        "domingo" | "domingos" | "dom" | "do" | "sunday" | "sun" | "su" => Some(7),
        _ => None,
    }
}

pub fn extract_days_from_text(text: &str) -> Vec<u8> {
    let norm = normalize_key(text);
    let mut days = Vec::new();

    let patterns = [
        (r"\b(lunes|lun|monday|mon)\b", 1u8),
        (r"\b(martes|mar|tuesday|tue)\b", 2),
        (r"\b(miercoles|mie|wednesday|wed)\b", 3),
        (r"\b(jueves|jue|thursday|thu)\b", 4),
        (r"\b(viernes|vie|friday|fri)\b", 5),
        (r"\b(sabados?|sab|saturday|sat)\b", 6),
        (r"\b(domingos?|dom|sunday|sun)\b", 7),
    ];
    for (pat, d) in patterns {
        if Regex::new(pat).unwrap().is_match(&norm) && !days.contains(&d) {
            days.push(d);
        }
    }

    // Compact Banner/PeopleSoft weekday codes like "LMV", "MJ", "L-M-V", "L/W/V"
    if days.is_empty() {
        let compact_re = Regex::new(r"\b([LMJVS]{2,5})\b").unwrap();
        if let Some(cap) = compact_re.captures(text) {
            let code = &cap[1];
            // Distinguish M (Martes) vs Miércoles if LMV appears
            for ch in code.chars() {
                let d = match ch {
                    'L' => Some(1),
                    'M' => {
                        if code == "LMV" {
                            Some(3)
                        } else {
                            Some(2)
                        }
                    }
                    'W' | 'I' => Some(3),
                    'J' => Some(4),
                    'V' => Some(5),
                    'S' => Some(6),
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

    days.sort();
    days
}

/// Extract a time range like "07:00 - 09:00", "9:00am-11:00am", "14:00 a 16:00", "7-9"
pub fn extract_time_pair(text: &str) -> Option<(String, String)> {
    let re = Regex::new(
        r"(?i)\b(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?\s*(?:[-–—]|a|hasta|to)\s*(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?\b",
    )
    .unwrap();

    for cap in re.captures_iter(text) {
        let mut h1: i32 = cap[1].parse().ok()?;
        let m1: i32 = cap.get(2).and_then(|v| v.as_str().parse().ok()).unwrap_or(0);
        let ap1 = cap.get(3).map(|v| v.as_str().to_lowercase());
        let mut h2: i32 = cap[4].parse().ok()?;
        let m2: i32 = cap.get(5).and_then(|v| v.as_str().parse().ok()).unwrap_or(0);
        let ap2 = cap.get(6).map(|v| v.as_str().to_lowercase());

        if h1 > 23 || h2 > 23 || m1 > 59 || m2 > 59 {
            continue;
        }
        // Require either colons, am/pm, or reasonable class hours (6..=22) so we don't match "1-3" credits
        let has_colon_or_ap = cap.get(2).is_some()
            || cap.get(5).is_some()
            || ap1.is_some()
            || ap2.is_some();
        if !has_colon_or_ap && (h1 < 6 || h2 < 7 || h1 > 21 || h2 > 22) {
            continue;
        }

        if let Some(ref a) = ap1 {
            if a.starts_with('p') && h1 < 12 {
                h1 += 12;
            } else if a.starts_with('a') && h1 == 12 {
                h1 = 0;
            }
        }
        if let Some(ref a) = ap2 {
            if a.starts_with('p') && h2 < 12 {
                h2 += 12;
            } else if a.starts_with('a') && h2 == 12 {
                h2 = 0;
            }
            if ap1.is_none() && a.starts_with('p') && h1 < 12 && h1 <= (h2 - 12) {
                h1 += 12;
            }
        }
        if !has_colon_or_ap && (1..=5).contains(&h1) {
            h1 += 12;
        }
        if h2 <= h1 && h2 < 12 {
            h2 += 12;
        }
        if h2 > h1 || (h2 == h1 && m2 > m1) {
            return Some((format!("{h1:02}:{m1:02}"), format!("{h2:02}:{m2:02}")));
        }
    }

    // Fallback: two adjacent HH:MM timestamps separated only by spaces (common when OCR omits thin hyphens)
    let space_pair_re = Regex::new(
        r"(?i)\b(\d{1,2}):(\d{2})\s*(am|pm|a\.m\.|p\.m\.)?\s+(\d{1,2}):(\d{2})\s*(am|pm|a\.m\.|p\.m\.)?\b",
    )
    .unwrap();
    for cap in space_pair_re.captures_iter(text) {
        let mut h1: i32 = cap[1].parse().ok()?;
        let m1: i32 = cap[2].parse().ok()?;
        let ap1 = cap.get(3).map(|v| v.as_str().to_lowercase());
        let mut h2: i32 = cap[4].parse().ok()?;
        let m2: i32 = cap[5].parse().ok()?;
        let ap2 = cap.get(6).map(|v| v.as_str().to_lowercase());
        if h1 > 23 || h2 > 23 || m1 > 59 || m2 > 59 {
            continue;
        }
        if let Some(ref a) = ap1 {
            if a.starts_with('p') && h1 < 12 { h1 += 12; }
            else if a.starts_with('a') && h1 == 12 { h1 = 0; }
        }
        if let Some(ref a) = ap2 {
            if a.starts_with('p') && h2 < 12 { h2 += 12; }
            else if a.starts_with('a') && h2 == 12 { h2 = 0; }
            if ap1.is_none() && a.starts_with('p') && h1 < 12 && h1 <= (h2 - 12) { h1 += 12; }
        }
        if h2 <= h1 && h2 < 12 {
            h2 += 12;
        }
        if h2 > h1 || (h2 == h1 && m2 > m1) {
            return Some((format!("{h1:02}:{m1:02}"), format!("{h2:02}:{m2:02}")));
        }
    }
    None
}

pub fn extract_room_and_code(text: &str) -> (String, String, String) {
    let code_re = Regex::new(r"\b([A-Z]{2,5}[\-\s]?\d{3,5}[A-Z]?)\b").unwrap();
    let code = code_re
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();

    let room_re = Regex::new(
        r"(?i)\b((?:ed(?:ificio)?\.?\s*[A-Za-z0-9\-]+\s*(?:·|,|-)?\s*)?(?:sal[oó]n|aula|lab(?:oratorio)?|bloque|auditorio|sala|ed(?:ificio)?\.?)\s*[A-Za-z0-9\-]+(?:\s*[A-Za-z0-9\-]+)?)",
    )
    .unwrap();
    let room = room_re
        .captures(text)
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();

    let prof_re = Regex::new(
        r"(?i)\b(?:prof(?:esor|a)?\.?|docente|ing\.?|dr\.?|dra\.?)\s+([A-ZÁÉÍÓÚÑa-záéíóúñ]+(?:\s+[A-ZÁÉÍÓÚÑa-záéíóúñ]+){0,2})",
    )
    .unwrap();
    let professor = prof_re
        .captures(text)
        .map(|c| c[0].trim().to_string())
        .unwrap_or_default();

    (code, room, professor)
}

pub fn detect_block_type(text: &str) -> String {
    let n = normalize_key(text);
    if n.contains("laboratorio") || n.contains("lab ") || n.starts_with("lab") {
        "laboratorio".into()
    } else if n.contains("tutoria") {
        "tutoria".into()
    } else if n.contains("monitoria") {
        "monitoria".into()
    } else if n.contains("seminario") {
        "seminario".into()
    } else {
        "clase".into()
    }
}

pub fn clean_class_title(raw: &str, code: &str, room: &str, professor: &str) -> String {
    let mut s = raw.to_string();
    // Remove time ranges (with or without dash) and stray HH:MM timestamps
    let time_re = Regex::new(
        r"(?i)\b\d{1,2}(?::\d{2})?\s*(?:am|pm|a\.m\.|p\.m\.)?\s*(?:[-–—]|a|hasta|to)\s*\d{1,2}(?::\d{2})?\s*(?:am|pm|a\.m\.|p\.m\.)?\b",
    )
    .unwrap();
    s = time_re.replace_all(&s, " ").to_string();
    let hhmm_re = Regex::new(r"(?i)\b\d{1,2}:\d{2}\s*(?:am|pm|a\.m\.|p\.m\.)?\b").unwrap();
    s = hhmm_re.replace_all(&s, " ").to_string();

    // Remove weekday names
    let day_re = Regex::new(
        r"(?i)\b(lunes|martes|mi[eé]rcoles|jueves|viernes|s[aá]bados?|domingos?|lun|mar|mi[eé]|jue|vie|s[aá]b|dom|monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tue|wed|thu|fri|sat|sun)\b",
    )
    .unwrap();
    s = day_re.replace_all(&s, " ").to_string();

    if !code.is_empty() {
        s = s.replace(code, " ");
    }
    if !room.is_empty() {
        s = s.replace(room, " ");
    }
    if !professor.is_empty() {
        s = s.replace(professor, " ");
    }

    // Remove separators and leftover noise
    let sep_re = Regex::new(r"[|·•;/\\]+|\b(?:hora|horario|d[ií]a|sal[oó]n|aula|clase|grupo\s*\d+|gr\.?\s*\d+|sec\.?\s*\d+|y)\b").unwrap();
    s = sep_re.replace_all(&s, " ").to_string();

    s = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| !c.is_alphanumeric() && c != ')')
        .to_string();
    s
}

pub fn parse_schedule_text(text: &str, source_format: &str) -> ScheduleParseResponse {
    let mut warnings = Vec::new();

    // First attempt: detect 2D column-aligned timetable layout (common in `pdftotext -layout`)
    let mut blocks = try_parse_column_layout_text(text);

    // Second attempt: line-by-line / multi-line university portal parser
    if blocks.is_empty() {
        blocks = parse_line_oriented_text(text);
    }

    if blocks.is_empty() {
        warnings.push(
            "No se detectaron clases automáticamente. Prueba incluir día, franja horaria (ej. 09:00-11:00) y nombre de la materia.".into(),
        );
    }

    ScheduleParseResponse {
        source_format: source_format.to_string(),
        raw_text_preview: text.chars().take(1500).collect(),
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

/// Parses column-aligned spatial tables (such as `pdftotext -layout` output where
/// Lunes / Martes / Miércoles / Jueves / Viernes appear on a header line with column offsets).
fn try_parse_column_layout_text(text: &str) -> Vec<ParsedScheduleCandidate> {
    let lines: Vec<&str> = text.lines().collect();
    let header_day_re =
        Regex::new(r"(?i)\b(lunes|martes|mi[eé]rcoles|jueves|viernes|s[aá]bado|domingo|lun|mar|mi[eé]|jue|vie|s[aá]b)\b")
            .unwrap();

    // Find a header line containing at least 3 distinct weekdays
    let mut header_idx = None;
    let mut columns: Vec<(usize, u8)> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let mut found = Vec::new();
        for m in header_day_re.find_iter(line) {
            if let Some(d) = parse_day_token(m.as_str()) {
                if !found.iter().any(|&(_, dd)| dd == d) {
                    found.push((m.start(), d));
                }
            }
        }
        if found.len() >= 3 {
            header_idx = Some(idx);
            columns = found;
            break;
        }
    }

    let Some(h_idx) = header_idx else {
        return Vec::new();
    };

    columns.sort_by_key(|(pos, _)| *pos);
    let mut bounds: Vec<(usize, usize, u8)> = Vec::new();
    for i in 0..columns.len() {
        let start = if i == 0 {
            columns[0].0.saturating_sub(4)
        } else {
            (columns[i - 1].0 + columns[i].0) / 2
        };
        let end = if i + 1 < columns.len() {
            (columns[i].0 + columns[i + 1].0) / 2
        } else {
            usize::MAX
        };
        bounds.push((start, end, columns[i].1));
    }

    let mut current_time: Option<(String, String)> = None;
    let mut results = Vec::new();

    for line in lines.iter().skip(h_idx + 1) {
        if line.trim().is_empty() {
            continue;
        }
        // Check left side for time label
        let left_slice_end = bounds[0].0.min(line.len());
        let left = &line[..left_slice_end];
        if let Some(tp) = extract_time_pair(left) {
            current_time = Some(tp);
        } else if let Some(single_re) = Regex::new(r"\b(\d{1,2}):(\d{2})\b").ok() {
            if let Some(cap) = single_re.captures(left) {
                if let (Ok(h), Ok(m)) = (cap[1].parse::<i32>(), cap[2].parse::<i32>()) {
                    let end_h = (h + 1).min(23);
                    current_time = Some((format!("{h:02}:{m:02}"), format!("{end_h:02}:{m:02}")));
                }
            }
        }

        let Some((ref st, ref et)) = current_time else {
            continue;
        };

        for &(col_s, col_e, day) in &bounds {
            if col_s >= line.len() {
                continue;
            }
            let safe_s = floor_char_boundary(line, col_s);
            let safe_e = if col_e == usize::MAX || col_e >= line.len() {
                line.len()
            } else {
                floor_char_boundary(line, col_e)
            };
            if safe_s >= safe_e {
                continue;
            }
            let cell = line[safe_s..safe_e].trim();
            if cell.len() < 3 || cell.chars().all(|c| !c.is_alphabetic()) {
                continue;
            }
            let (cell_st, cell_et) = extract_time_pair(cell).unwrap_or_else(|| (st.clone(), et.clone()));
            let (code, room, prof) = extract_room_and_code(cell);
            let title = clean_class_title(cell, &code, &room, &prof);
            if title.len() >= 3 {
                results.push(ParsedScheduleCandidate {
                    title: title.clone(),
                    course_code: code,
                    day_of_week: day,
                    day_name: weekday_name_es(day).into(),
                    start_time: cell_st,
                    end_time: cell_et,
                    room,
                    professor: prof,
                    block_type: detect_block_type(cell),
                    color: pick_course_color(&title),
                    confidence: 0.86,
                    source_snippet: cell.to_string(),
                    conflict_warning: None,
                });
            }
        }
    }

    results
}

fn parse_line_oriented_text(text: &str) -> Vec<ParsedScheduleCandidate> {
    let mut results = Vec::new();
    let mut active_day: Option<u8> = None;
    let mut pending_title: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let days = extract_days_from_text(line);
        let time_pair = extract_time_pair(line);

        // Standalone day heading (e.g. "LUNES" or "Martes:")
        if days.len() == 1 && time_pair.is_none() && line.split_whitespace().count() <= 2 {
            active_day = Some(days[0]);
            pending_title = None;
            continue;
        }

        if let Some((start_time, end_time)) = time_pair {
            let effective_days = if !days.is_empty() {
                days
            } else if let Some(ad) = active_day {
                vec![ad]
            } else {
                Vec::new()
            };
            if effective_days.is_empty() {
                continue;
            }

            let (code, room, prof) = extract_room_and_code(line);
            let mut title = clean_class_title(line, &code, &room, &prof);
            if title.len() < 3 {
                if let Some(ref pt) = pending_title {
                    title = pt.clone();
                }
            }
            if title.len() < 2 {
                continue;
            }

            let btype = detect_block_type(line);
            let color = pick_course_color(&title);
            for day in effective_days {
                results.push(ParsedScheduleCandidate {
                    title: title.clone(),
                    course_code: code.clone(),
                    day_of_week: day,
                    day_name: weekday_name_es(day).into(),
                    start_time: start_time.clone(),
                    end_time: end_time.clone(),
                    room: room.clone(),
                    professor: prof.clone(),
                    block_type: btype.clone(),
                    color: color.clone(),
                    confidence: 0.90,
                    source_snippet: line.to_string(),
                    conflict_warning: None,
                });
            }
            pending_title = None;
        } else if days.is_empty() && line.len() >= 4 && line.len() <= 80 {
            // Could be a subject title immediately preceding its time/day line
            let (code, room, prof) = extract_room_and_code(line);
            let candidate = clean_class_title(line, &code, &room, &prof);
            if candidate.len() >= 4 {
                pending_title = Some(candidate);
            }
        }
    }

    results
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiline_university_schedule_text() {
        let sample = r#"
            Lunes | 07:00 - 09:00 | MAT-1210 Cálculo Diferencial | Salón 302 | Prof. Mora
            Miércoles | 07:00 - 09:00 | MAT-1210 Cálculo Diferencial | Salón 302
            Martes y Jueves 14:00-16:00 Álgebra Lineal Edificio 67 Salón 210
            Viernes 09:00 a 11:00 Laboratorio de Física Mecánica Lab 2
        "#;
        let resp = parse_schedule_text(sample, "test");
        assert_eq!(resp.blocks.len(), 5);
        assert_eq!(resp.blocks[0].day_of_week, 1);
        assert_eq!(resp.blocks[0].start_time, "07:00");
        assert_eq!(resp.blocks[0].end_time, "09:00");
        assert!(resp.blocks[0].title.contains("Cálculo Diferencial"));
        assert_eq!(resp.blocks[2].day_of_week, 2);
        assert_eq!(resp.blocks[3].day_of_week, 4);
        assert_eq!(resp.blocks[4].block_type, "laboratorio");
    }

    #[test]
    fn extracts_dashless_ocr_time_pair_and_cleans_title() {
        let raw = "11:00 13:00 Fisica Mecanica Salon 205";
        let pair = extract_time_pair(raw).unwrap();
        assert_eq!(pair, ("11:00".into(), "13:00".into()));
        let (code, room, prof) = extract_room_and_code(raw);
        let title = clean_class_title(raw, &code, &room, &prof);
        assert_eq!(title, "Fisica Mecanica");
        assert_eq!(room, "Salon 205");
    }
}
