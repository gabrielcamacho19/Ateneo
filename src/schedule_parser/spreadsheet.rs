use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Data, Reader};

use crate::db::normalize_key;
use crate::error::{AppError, AppResult};
use crate::models::{
    pick_course_color, weekday_name_es, ParsedScheduleCandidate, ScheduleParseResponse,
    ScheduleParseStats,
};
use crate::schedule_parser::text_parser::{
    clean_class_title, detect_block_type, extract_days_from_text, extract_room_and_code,
    extract_time_pair, parse_day_token,
};

pub fn parse_excel_bytes(bytes: &[u8]) -> AppResult<ScheduleParseResponse> {
    let cursor = Cursor::new(bytes.to_vec());
    let mut workbook = open_workbook_auto_from_rs(cursor)
        .map_err(|e| AppError::BadRequest(format!("No se pudo leer archivo Excel/ODS: {e}")))?;

    let mut rows: Vec<Vec<String>> = Vec::new();
    if let Some(sheet_name) = workbook.sheet_names().first().cloned() {
        if let Ok(range) = workbook.worksheet_range(&sheet_name) {
            for r in range.rows() {
                let row_strings: Vec<String> = r.iter().map(cell_to_string).collect();
                if row_strings.iter().any(|c| !c.trim().is_empty()) {
                    rows.push(row_strings);
                }
            }
        }
    }

    Ok(parse_grid_rows(&rows, "spreadsheet_excel"))
}

pub fn parse_csv_text(text: &str) -> ScheduleParseResponse {
    // Auto-detect delimiter (',' vs ';' vs '\t' — Excel in Spanish/LatAm often exports ';')
    let first_line = text.lines().next().unwrap_or("");
    let delimiter = if first_line.matches(';').count() > first_line.matches(',').count() {
        b';'
    } else if first_line.matches('\t').count() > first_line.matches(',').count() {
        b'\t'
    } else {
        b','
    };

    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());

    let mut rows: Vec<Vec<String>> = Vec::new();
    for rec in rdr.records().flatten() {
        let row: Vec<String> = rec.iter().map(|s| s.trim().to_string()).collect();
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }

    parse_grid_rows(&rows, "spreadsheet_csv")
}

fn parse_grid_rows(rows: &[Vec<String>], source_format: &str) -> ScheduleParseResponse {
    let preview = rows
        .iter()
        .take(25)
        .map(|r| r.join(" | "))
        .collect::<Vec<_>>()
        .join("\n");

    let mut warnings = Vec::new();
    // Shape A: Matrix timetable (columns = Hora | Lunes | Martes | ...)
    let mut blocks = try_parse_matrix(rows);

    // Shape B: Relational row-per-class table (Día | Inicio | Fin | Materia | Salón | Profesor)
    if blocks.is_empty() {
        blocks = try_parse_tabular_rows(rows);
    }

    if blocks.is_empty() {
        warnings.push(
            "No se reconocieron columnas de horario en la hoja. Usa columnas por día (Lunes..Sábado) o una tabla con Día, Inicio, Fin y Materia.".into(),
        );
    }

    ScheduleParseResponse {
        source_format: source_format.to_string(),
        raw_text_preview: preview.chars().take(1500).collect(),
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

fn try_parse_matrix(rows: &[Vec<String>]) -> Vec<ParsedScheduleCandidate> {
    let mut header_row_idx = None;
    let mut day_cols: Vec<(usize, u8)> = Vec::new();

    for (r_idx, row) in rows.iter().enumerate().take(6) {
        let mut found = Vec::new();
        for (c_idx, cell) in row.iter().enumerate() {
            if let Some(d) = parse_day_token(cell) {
                found.push((c_idx, d));
            }
        }
        if found.len() >= 3 {
            header_row_idx = Some(r_idx);
            day_cols = found;
            break;
        }
    }

    let Some(h_idx) = header_row_idx else {
        return Vec::new();
    };

    let mut raw_entries: Vec<ParsedScheduleCandidate> = Vec::new();

    for row in rows.iter().skip(h_idx + 1) {
        let time_cell = row.first().map(|s| s.as_str()).unwrap_or("");
        let row_time = extract_time_pair(time_cell).or_else(|| parse_single_hour_slot(time_cell));

        for &(c_idx, day) in &day_cols {
            let cell = row.get(c_idx).map(|s| s.trim()).unwrap_or("");
            if cell.len() < 2 {
                continue;
            }
            let Some((st, et)) = extract_time_pair(cell).or_else(|| row_time.clone()) else {
                continue;
            };
            let (code, room, prof) = extract_room_and_code(cell);
            let title = clean_class_title(cell, &code, &room, &prof);
            if title.len() < 2 {
                continue;
            }

            // Merge consecutive slots with the same day & subject (e.g. 07:00-08:00 + 08:00-09:00 -> 07:00-09:00)
            if let Some(prev) = raw_entries.iter_mut().find(|p| {
                p.day_of_week == day
                    && p.end_time == st
                    && normalize_key(&p.title) == normalize_key(&title)
            }) {
                prev.end_time = et;
                continue;
            }

            raw_entries.push(ParsedScheduleCandidate {
                title: title.clone(),
                course_code: code,
                day_of_week: day,
                day_name: weekday_name_es(day).into(),
                start_time: st,
                end_time: et,
                room,
                professor: prof,
                block_type: detect_block_type(cell),
                color: pick_course_color(&title),
                confidence: 0.95,
                source_snippet: cell.to_string(),
                conflict_warning: None,
            });
        }
    }

    raw_entries
}

fn try_parse_tabular_rows(rows: &[Vec<String>]) -> Vec<ParsedScheduleCandidate> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut col_day = None;
    let mut col_start = None;
    let mut col_end = None;
    let mut col_range = None;
    let mut col_title = None;
    let mut col_room = None;
    let mut col_prof = None;
    let mut col_code = None;
    let mut start_row = 0usize;

    for (idx, cell) in rows[0].iter().enumerate() {
        let k = normalize_key(cell);
        if k.contains("dia") || k.contains("day") {
            col_day = Some(idx);
            start_row = 1;
        } else if k.contains("inicio") || k.contains("desde") || k == "start" {
            col_start = Some(idx);
            start_row = 1;
        } else if k.contains("fin") || k.contains("hasta") || k == "end" {
            col_end = Some(idx);
            start_row = 1;
        } else if k.contains("hora") || k.contains("franja") || k.contains("time") {
            col_range = Some(idx);
            start_row = 1;
        } else if k.contains("materia") || k.contains("asignatura") || k.contains("clase") || k.contains("curso") || k.contains("titulo") || k.contains("subject") {
            col_title = Some(idx);
            start_row = 1;
        } else if k.contains("salon") || k.contains("aula") || k.contains("lugar") || k.contains("room") || k.contains("edificio") {
            col_room = Some(idx);
            start_row = 1;
        } else if k.contains("prof") || k.contains("docente") || k.contains("teacher") {
            col_prof = Some(idx);
            start_row = 1;
        } else if k.contains("cod") || k.contains("nrc") || k.contains("crn") || k.contains("code") {
            col_code = Some(idx);
            start_row = 1;
        }
    }

    let mut results = Vec::new();
    for row in rows.iter().skip(start_row) {
        let joined = row.join(" ");
        let days = col_day
            .and_then(|i| row.get(i))
            .map(|s| extract_days_from_text(s))
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| extract_days_from_text(&joined));

        if days.is_empty() {
            continue;
        }

        let time_pair = match (col_start.and_then(|i| row.get(i)), col_end.and_then(|i| row.get(i))) {
            (Some(s), Some(e)) => normalize_single_time(s).zip(normalize_single_time(e)),
            _ => col_range
                .and_then(|i| row.get(i))
                .and_then(|r| extract_time_pair(r))
                .or_else(|| extract_time_pair(&joined)),
        };

        let Some((st, et)) = time_pair else {
            continue;
        };

        let title = col_title
            .and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                let (c, r, p) = extract_room_and_code(&joined);
                clean_class_title(&joined, &c, &r, &p)
            });

        if title.len() < 2 {
            continue;
        }

        let room = col_room.and_then(|i| row.get(i)).cloned().unwrap_or_default();
        let prof = col_prof.and_then(|i| row.get(i)).cloned().unwrap_or_default();
        let code = col_code.and_then(|i| row.get(i)).cloned().unwrap_or_default();

        for day in days {
            results.push(ParsedScheduleCandidate {
                title: title.clone(),
                course_code: code.clone(),
                day_of_week: day,
                day_name: weekday_name_es(day).into(),
                start_time: st.clone(),
                end_time: et.clone(),
                room: room.clone(),
                professor: prof.clone(),
                block_type: detect_block_type(&joined),
                color: pick_course_color(&title),
                confidence: 0.96,
                source_snippet: joined.clone(),
                conflict_warning: None,
            });
        }
    }

    results
}

fn parse_single_hour_slot(s: &str) -> Option<(String, String)> {
    let st = normalize_single_time(s)?;
    let parts: Vec<&str> = st.split(':').collect();
    let h: i32 = parts[0].parse().ok()?;
    let m: i32 = parts[1].parse().ok()?;
    let eh = (h + 1).min(23);
    Some((st, format!("{eh:02}:{m:02}")))
}

fn normalize_single_time(s: &str) -> Option<String> {
    let clean = s.trim().to_lowercase();
    let re = regex::Regex::new(r"^(\d{1,2})(?::(\d{2}))?(?::\d{2})?\s*(am|pm)?$").ok()?;
    let cap = re.captures(&clean)?;
    let mut h: i32 = cap[1].parse().ok()?;
    let m: i32 = cap.get(2).and_then(|v| v.as_str().parse().ok()).unwrap_or(0);
    if let Some(ap) = cap.get(3) {
        if ap.as_str() == "pm" && h < 12 {
            h += 12;
        } else if ap.as_str() == "am" && h == 12 {
            h = 0;
        }
    }
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some(format!("{h:02}:{m:02}"))
    } else {
        None
    }
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            // Excel stores times as fractions of a day (0.0 .. 1.0)
            if *f > 0.0 && *f < 1.0 {
                let total_mins = (f * 1440.0).round() as i32;
                format!("{:02}:{:02}", (total_mins / 60) % 24, total_mins % 60)
            } else {
                format!("{f}")
            }
        }
        Data::DateTime(dt) => {
            let frac = dt.as_f64().fract();
            let total_mins = (frac * 1440.0).round() as i32;
            format!("{:02}:{:02}", (total_mins / 60) % 24, total_mins % 60)
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_matrix_csv_and_merges_adjacent_slots() {
        let csv_data = "Hora;Lunes;Martes;Miércoles;Jueves;Viernes\n\
                        07:00-08:00;Cálculo Diferencial Salón 302;;Cálculo Diferencial Salón 302;;\n\
                        08:00-09:00;Cálculo Diferencial Salón 302;;Cálculo Diferencial Salón 302;;\n\
                        14:00-16:00;;Álgebra Lineal;;Estructuras de Datos Lab 404;\n";
        let res = parse_csv_text(csv_data);
        assert_eq!(res.blocks.len(), 4);
        let mon_calc = res.blocks.iter().find(|b| b.day_of_week == 1).unwrap();
        assert_eq!(mon_calc.start_time, "07:00");
        assert_eq!(mon_calc.end_time, "09:00");
    }

    #[test]
    fn parses_tabular_csv_schedule() {
        let csv_data = "Día,Inicio,Fin,Materia,Salón,Profesor\n\
                        Lunes,09:00,11:00,Física Mecánica,Edificio 52 - 205,Dra. Mejía\n\
                        Miércoles,09:00,11:00,Física Mecánica,Edificio 52 - 205,Dra. Mejía\n";
        let res = parse_csv_text(csv_data);
        assert_eq!(res.blocks.len(), 2);
        assert_eq!(res.blocks[0].room, "Edificio 52 - 205");
        assert_eq!(res.blocks[0].professor, "Dra. Mejía");
    }
}
