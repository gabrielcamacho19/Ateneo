use chrono::{Datelike, Duration, NaiveDate};
use regex::Regex;

use crate::db::normalize_key;
use crate::models::{
    pick_course_color, weekday_ical_byday, weekday_name_es, CalendarSyncLinks, ConflictInfo,
    Course, SemanticChip, VoiceParseResult,
};

#[derive(Debug, Clone)]
pub struct NlpContext<'a> {
    pub reference_date: NaiveDate,
    pub courses: &'a [Course],
}

/// Pure-Rust deterministic Spanish Academic Natural Language Parser.
/// Extracts date, time range (with LatAm university AM/PM disambiguation),
/// recurrence rules, academic event category, course matching, location/room,
/// grade weight %, custom reminders, and clean event title.
pub fn parse_spanish_voice_event(
    raw_transcript: &str,
    ctx: &NlpContext<'_>,
    conflicts: Vec<ConflictInfo>,
    links: CalendarSyncLinks,
) -> VoiceParseResult {
    let original = raw_transcript.trim();
    let norm = preprocess_spanish_numbers(&normalize_key(original));

    let mut chips: Vec<SemanticChip> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut confidence: f32 = 0.55;

    // 1. Detect category & default duration/priority/reminders
    let (category, category_label, default_duration_mins, priority, mut reminders, default_color) =
        detect_category(&norm);
    if category != "otro" {
        confidence += 0.10;
        chips.push(SemanticChip {
            kind: "category".into(),
            label: "Tipo".into(),
            value: category_label.to_string(),
        });
    }

    // 2. Detect recurrence ("todos los martes", "cada lunes y miércoles")
    let (recurrence_rule, recurrence_days) = extract_recurrence(&norm);
    if let Some(ref rr) = recurrence_rule {
        let label = recurrence_days
            .iter()
            .map(|d| weekday_name_es(*d))
            .collect::<Vec<_>>()
            .join(", ");
        chips.push(SemanticChip {
            kind: "recurrence".into(),
            label: "Repetición".into(),
            value: format!("Semanal ({label})"),
        });
        let _ = rr;
    }

    // 3. Extract date (explicit DD de mes, DD/MM, relative days, weekdays)
    let (event_date, date_matched) = extract_date(&norm, ctx.reference_date, &recurrence_days);
    if date_matched {
        confidence += 0.15;
    } else {
        warnings.push("No se mencionó una fecha específica; se asignó el día de hoy.".into());
    }
    let weekday = event_date.weekday().number_from_monday() as u8;
    let day_label = format!(
        "{} {}",
        weekday_name_es(weekday),
        format_date_es(event_date)
    );
    chips.push(SemanticChip {
        kind: "day".into(),
        label: "Fecha".into(),
        value: day_label.clone(),
    });

    // 4. Extract time range or single time
    let (start_time, end_time, time_matched) = extract_time_range(&norm, default_duration_mins);
    if time_matched {
        confidence += 0.15;
    } else {
        warnings.push("No se detectó hora exacta; se propuso una franja por defecto editable.".into());
    }
    chips.push(SemanticChip {
        kind: "time".into(),
        label: "Franja".into(),
        value: format!("{start_time} – {end_time}"),
    });

    // 5. Extract location / room / virtual platform
    let location = extract_location(original, &norm);
    if !location.is_empty() {
        chips.push(SemanticChip {
            kind: "location".into(),
            label: "Lugar".into(),
            value: location.clone(),
        });
    }

    // 6. Extract grade weight percentage ("vale 25%", "del 30 por ciento")
    let weight_percent = extract_weight_percent(&norm);
    if let Some(w) = weight_percent {
        chips.push(SemanticChip {
            kind: "weight".into(),
            label: "Valor".into(),
            value: format!("{w:.0}% de la nota"),
        });
    }

    // 7. Extract custom reminder ("recuérdame 45 minutos antes", "avísame 2 horas antes")
    if let Some(custom_rem) = extract_custom_reminder(&norm) {
        if !reminders.contains(&custom_rem) {
            reminders.push(custom_rem);
            reminders.sort_by(|a, b| b.cmp(a));
        }
        chips.push(SemanticChip {
            kind: "reminder".into(),
            label: "Aviso extra".into(),
            value: format_reminder_es(custom_rem),
        });
    }

    // 8. Match against existing student courses (accent-insensitive + fuzzy token overlap)
    let matched_course = match_existing_course(&norm, ctx.courses);
    let (course_id, course_name, color) = if let Some(c) = matched_course {
        confidence += 0.08;
        chips.push(SemanticChip {
            kind: "subject".into(),
            label: "Materia".into(),
            value: c.name.clone(),
        });
        (Some(c.id.clone()), c.name.clone(), c.color.clone())
    } else {
        let inferred = infer_subject_from_text(original);
        if !inferred.is_empty() {
            chips.push(SemanticChip {
                kind: "subject".into(),
                label: "Materia".into(),
                value: inferred.clone(),
            });
            let c = if category == "parcial" || category == "quiz" {
                default_color.to_string()
            } else {
                pick_course_color(&inferred)
            };
            (None, inferred, c)
        } else {
            (None, String::new(), default_color.to_string())
        }
    };

    // 9. Construct crisp, natural event title
    let title = build_clean_title(original, &category, category_label, &course_name);

    VoiceParseResult {
        transcript: original.to_string(),
        title,
        category: category.to_string(),
        course_id,
        course_name,
        event_date: event_date.format("%Y-%m-%d").to_string(),
        day_label,
        start_time,
        end_time,
        location,
        priority: priority.to_string(),
        recurrence_rule,
        reminder_minutes: reminders,
        weight_percent,
        color,
        confidence: confidence.clamp(0.4, 0.99),
        chips,
        conflicts,
        warnings,
        calendar_links: links,
    }
}

fn preprocess_spanish_numbers(input: &str) -> String {
    let mut s = format!(" {input} ");
    let replacements = [
        (" mediodia ", " 12:00 "),
        (" medio dia ", " 12:00 "),
        (" medianoche ", " 00:00 "),
        (" una ", " 1 "),
        (" dos ", " 2 "),
        (" tres ", " 3 "),
        (" cuatro ", " 4 "),
        (" cinco ", " 5 "),
        (" seis ", " 6 "),
        (" siete ", " 7 "),
        (" ocho ", " 8 "),
        (" nueve ", " 9 "),
        (" diez ", " 10 "),
        (" once ", " 11 "),
        (" doce ", " 12 "),
        (" trece ", " 13 "),
        (" catorce ", " 14 "),
        (" quince ", " 15 "),
        (" dieciseis ", " 16 "),
        (" diecisiete ", " 17 "),
        (" dieciocho ", " 18 "),
        (" diecinueve ", " 19 "),
        (" veinte ", " 20 "),
    ];
    for (from, to) in replacements {
        s = s.replace(from, to);
    }
    s.trim().to_string()
}

fn detect_category(
    norm: &str,
) -> (&'static str, &'static str, i32, &'static str, Vec<i32>, &'static str) {
    let has = |words: &[&str]| {
        words.iter().any(|w| {
            let re = Regex::new(&format!(r"\b{}\b", regex::escape(w))).unwrap();
            re.is_match(norm)
        })
    };

    if has(&["parcial", "examen", "final", "supletorio", "habilitacion", "midterm"]) {
        ("parcial", "Parcial / Examen", 120, "alta", vec![1440, 120, 30], "#C84B31")
    } else if has(&["quiz", "quices", "evaluacion", "control", "test", "prueba"]) {
        ("quiz", "Quiz", 60, "alta", vec![1440, 60, 15], "#C84B31")
    } else if has(&["sustentacion", "exposicion", "presentacion", "defensa", "ponencia"]) {
        ("sustentacion", "Sustentación", 90, "alta", vec![1440, 120, 30], "#9A6B2F")
    } else if has(&[
        "entrega", "taller", "tarea", "proyecto", "informe", "ensayo", "laboratorio", "lab", "trabajo",
    ]) {
        ("entrega", "Entrega / Taller", 60, "media", vec![1440, 120], "#9A6B2F")
    } else if has(&["tutoria", "monitoria", "asesoria", "repaso"]) {
        ("tutoria", "Tutoría / Monitoría", 90, "media", vec![60, 15], "#2D6A4F")
    } else if has(&["reunion", "grupo", "equipo", "estudio", "junta", "llamada"]) {
        ("reunion", "Reunión de Estudio", 60, "media", vec![60, 15], "#1E4D6B")
    } else if has(&["clase", "catedra", "seminario", "conferencia", "charla"]) {
        ("clase", "Clase / Seminario", 120, "media", vec![30, 10], "#1E4D6B")
    } else {
        ("otro", "Evento Académico", 60, "media", vec![60, 15], "#1E4D6B")
    }
}

fn extract_recurrence(norm: &str) -> (Option<String>, Vec<u8>) {
    let rec_re = Regex::new(r"\b(todos los|todas las|cada|semanalmente|todas semanas)\b").unwrap();
    if !rec_re.is_match(norm) {
        return (None, Vec::new());
    }
    let days = find_mentioned_weekdays(norm);
    if days.is_empty() {
        return (Some("FREQ=WEEKLY".into()), Vec::new());
    }
    let byday: Vec<&str> = days.iter().map(|d| weekday_ical_byday(*d)).collect();
    (Some(format!("FREQ=WEEKLY;BYDAY={}", byday.join(","))), days)
}

fn find_mentioned_weekdays(norm: &str) -> Vec<u8> {
    let map = [
        ("lunes", 1u8),
        ("martes", 2),
        ("miercoles", 3),
        ("jueves", 4),
        ("viernes", 5),
        ("sabado", 6),
        ("sabados", 6),
        ("domingo", 7),
        ("domingos", 7),
    ];
    let mut found = Vec::new();
    for (word, num) in map {
        let re = Regex::new(&format!(r"\b{word}\b")).unwrap();
        if re.is_match(norm) && !found.contains(&num) {
            found.push(num);
        }
    }
    found.sort();
    found
}

fn extract_date(norm: &str, today: NaiveDate, recurrence_days: &[u8]) -> (NaiveDate, bool) {
    // 1. Explicit numeric date: DD/MM/YYYY or DD/MM or DD-MM-YYYY
    let dmy_re = Regex::new(r"\b(\d{1,2})[/\-](\d{1,2})(?:[/\-](\d{2,4}))?\b").unwrap();
    if let Some(cap) = dmy_re.captures(norm) {
        if let (Ok(d), Ok(m)) = (cap[1].parse::<u32>(), cap[2].parse::<u32>()) {
            // Avoid mistaking time range "9-11" for September 11 unless explicitly preceded by date words or month > 12 check
            let match_str = cap.get(0).map(|m| m.as_str()).unwrap_or("");
            let is_slash = match_str.contains('/');
            let has_year = cap.get(3).is_some();
            if is_slash || has_year {
                let year = cap
                    .get(3)
                    .and_then(|y| y.as_str().parse::<i32>().ok())
                    .map(|y| if y < 100 { 2000 + y } else { y })
                    .unwrap_or_else(|| {
                        let cand = NaiveDate::from_ymd_opt(today.year(), m, d);
                        if cand.map(|c| c < today).unwrap_or(false) {
                            today.year() + 1
                        } else {
                            today.year()
                        }
                    });
                if let Some(dt) = NaiveDate::from_ymd_opt(year, m, d) {
                    return (dt, true);
                }
            }
        }
    }

    // 2. Explicit Spanish month name: "15 de mayo", "el 3 de abril de 2026"
    let month_re = Regex::new(
        r"\b(\d{1,2})\s+de\s+(enero|febrero|marzo|abril|mayo|junio|julio|agosto|septiembre|setiembre|octubre|noviembre|diciembre)(?:\s+(?:de|del)\s+(\d{4}))?\b",
    )
    .unwrap();
    if let Some(cap) = month_re.captures(norm) {
        if let Ok(day) = cap[1].parse::<u32>() {
            let month = spanish_month_to_num(&cap[2]);
            let year = cap
                .get(3)
                .and_then(|y| y.as_str().parse::<i32>().ok())
                .unwrap_or_else(|| {
                    let cand = NaiveDate::from_ymd_opt(today.year(), month, day);
                    if cand.map(|c| c < today).unwrap_or(false) {
                        today.year() + 1
                    } else {
                        today.year()
                    }
                });
            if let Some(dt) = NaiveDate::from_ymd_opt(year, month, day) {
                return (dt, true);
            }
        }
    }

    // 3. Relative phrases: pasado mañana, mañana, hoy, en N días, dentro de N semanas
    if norm.contains("pasado manana") {
        return (today + Duration::days(2), true);
    }
    let rel_days_re = Regex::new(r"\b(?:en|dentro de)\s+(\d+)\s+dias?\b").unwrap();
    if let Some(cap) = rel_days_re.captures(norm) {
        if let Ok(n) = cap[1].parse::<i64>() {
            return (today + Duration::days(n), true);
        }
    }
    let rel_weeks_re = Regex::new(r"\b(?:en|dentro de)\s+(\d+)\s+semanas?\b").unwrap();
    if let Some(cap) = rel_weeks_re.captures(norm) {
        if let Ok(n) = cap[1].parse::<i64>() {
            return (today + Duration::days(n * 7), true);
        }
    }

    // Careful: "de la mañana" is a time-of-day phrase, NOT tomorrow!
    let tomorrow_re = Regex::new(r"(?:^|\s)manana(?:\s|$|,)").unwrap();
    let morning_re = Regex::new(r"\bde\s+la\s+manana\b|\ben\s+la\s+manana\b|\bpor\s+la\s+manana\b").unwrap();
    let cleaned_without_morning = morning_re.replace_all(norm, " ");
    if tomorrow_re.is_match(&cleaned_without_morning) {
        return (today + Duration::days(1), true);
    }
    if Regex::new(r"\bhoy\b").unwrap().is_match(norm) {
        return (today, true);
    }

    // 4. Weekday name ("el martes", "este jueves", "el próximo viernes", "el martes de la otra semana")
    let weekdays = if !recurrence_days.is_empty() {
        recurrence_days.to_vec()
    } else {
        find_mentioned_weekdays(norm)
    };
    if let Some(&target_wd) = weekdays.first() {
        let today_wd = today.weekday().number_from_monday() as i64;
        let mut diff = (target_wd as i64 - today_wd).rem_euclid(7);
        let force_next_week = norm.contains("otra semana")
            || norm.contains("siguiente semana")
            || norm.contains("proxima semana")
            || norm.contains("que viene");
        if diff == 0 {
            diff = if norm.contains("este") && !force_next_week { 0 } else { 7 };
        } else if force_next_week && diff < 7 {
            diff += 7;
        }
        return (today + Duration::days(diff), true);
    }

    // 5. "el 20" (standalone day of month after "el" or "para el")
    let dom_re = Regex::new(r"\b(?:para\s+el|el\s+dia)\s+(\d{1,2})\b").unwrap();
    if let Some(cap) = dom_re.captures(norm) {
        if let Ok(day) = cap[1].parse::<u32>() {
            if (1..=31).contains(&day) {
                if let Some(dt) = NaiveDate::from_ymd_opt(today.year(), today.month(), day) {
                    if dt >= today {
                        return (dt, true);
                    }
                }
                let next_month = if today.month() == 12 {
                    (today.year() + 1, 1)
                } else {
                    (today.year(), today.month() + 1)
                };
                if let Some(dt) = NaiveDate::from_ymd_opt(next_month.0, next_month.1, day) {
                    return (dt, true);
                }
            }
        }
    }

    (today, false)
}

fn extract_time_range(norm: &str, default_duration_mins: i32) -> (String, String, bool) {
    // Normalize Spanish colloquial minutes: "9 y media" -> "9:30", "8 y cuarto" -> "8:15"
    let s_media = Regex::new(r"\b(\d{1,2})\s+y\s+media\b")
        .unwrap()
        .replace_all(norm, "$1:30")
        .to_string();
    let s_cuarto = Regex::new(r"\b(\d{1,2})\s+y\s+cuarto\b")
        .unwrap()
        .replace_all(&s_media, "$1:15")
        .to_string();
    let work = s_cuarto;

    let global_pm = work.contains("de la tarde")
        || work.contains("de la noche")
        || work.contains("en la tarde")
        || work.contains("en la noche")
        || work.contains("por la tarde")
        || work.contains("por la noche");
    let global_am = work.contains("de la manana")
        || work.contains("en la manana")
        || work.contains("por la manana");

    // Pattern A: explicit range "de 9 a 11", "de 9-11", "9:30 a 11:00", "de 2 pm a 4 pm", "entre las 8 y las 10"
    let range_re = Regex::new(
        r"(?:\bde\s+(?:las\s+)?|\bdesde\s+(?:las\s+)?|\bentre\s+(?:las\s+)?)?(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?\s*(?:a\s+(?:las\s+)?|hasta\s+(?:las\s+)?|y\s+(?:las\s+)?|[-–—])\s*(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?(?:\s+de\s+la\s+(manana|tarde|noche))?",
    )
    .unwrap();

    for cap in range_re.captures_iter(&work) {
        let h1: i32 = cap[1].parse().unwrap_or(99);
        let m1: i32 = cap.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        let ap1 = cap.get(3).map(|m| m.as_str());
        let h2: i32 = cap[4].parse().unwrap_or(99);
        let m2: i32 = cap.get(5).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        let ap2 = cap.get(6).map(|m| m.as_str());
        let period = cap.get(7).map(|m| m.as_str());

        if h1 > 23 || h2 > 23 || m1 > 59 || m2 > 59 {
            continue;
        }
        // Guard: ignore accidental hyphenated course codes like "MAT-1210" (already >23) or room "67-302" (>23).
        // Also ignore date patterns like "15-05" if preceded by "el " without "de "/"a "
        let full = cap.get(0).map(|m| m.as_str()).unwrap_or("");
        if full.contains('-') && h1 > 20 && h2 <= 12 {
            continue;
        }

        let (sh, eh) = disambiguate_range_hours(h1, ap1, h2, ap2, period, global_am, global_pm);
        let start_total = sh * 60 + m1;
        let mut end_total = eh * 60 + m2;
        if end_total <= start_total {
            if end_total + 12 * 60 > start_total && end_total + 12 * 60 <= 23 * 60 + 59 {
                end_total += 12 * 60;
            } else {
                end_total = (start_total + default_duration_mins).min(23 * 60 + 55);
            }
        }
        return (fmt_mins(start_total), fmt_mins(end_total), true);
    }

    // Pattern B: single time "a las 10", "a las 3:30 pm", "a las 2 de la tarde", "14:00"
    let single_re = Regex::new(
        r"(?:\ba\s+las\s+|\ba\s+la\s+|\bhora\s+)(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?(?:\s+de\s+la\s+(manana|tarde|noche))?",
    )
    .unwrap();
    if let Some(cap) = single_re.captures(&work) {
        let h: i32 = cap[1].parse().unwrap_or(9);
        let m: i32 = cap.get(2).and_then(|v| v.as_str().parse().ok()).unwrap_or(0);
        let ap = cap.get(3).map(|v| v.as_str());
        let period = cap.get(4).map(|v| v.as_str());
        if h <= 23 && m <= 59 {
            let sh = disambiguate_single_hour(h, ap, period, global_am, global_pm);
            let start_total = sh * 60 + m;
            let end_total = (start_total + default_duration_mins).min(23 * 60 + 55);
            return (fmt_mins(start_total), fmt_mins(end_total), true);
        }
    }

    // Pattern C: explicit HH:MM anywhere
    let hhmm_re = Regex::new(r"\b(\d{1,2}):(\d{2})\s*(am|pm|a\.m\.|p\.m\.)?\b").unwrap();
    if let Some(cap) = hhmm_re.captures(&work) {
        let h: i32 = cap[1].parse().unwrap_or(9);
        let m: i32 = cap[2].parse().unwrap_or(0);
        let ap = cap.get(3).map(|v| v.as_str());
        if h <= 23 && m <= 59 {
            let sh = disambiguate_single_hour(h, ap, None, global_am, global_pm);
            let start_total = sh * 60 + m;
            let end_total = (start_total + default_duration_mins).min(23 * 60 + 55);
            return (fmt_mins(start_total), fmt_mins(end_total), true);
        }
    }

    // Default fallback
    let start_total = 9 * 60;
    let end_total = start_total + default_duration_mins;
    (fmt_mins(start_total), fmt_mins(end_total), false)
}

fn disambiguate_single_hour(
    h: i32,
    ap: Option<&str>,
    period: Option<&str>,
    global_am: bool,
    global_pm: bool,
) -> i32 {
    if h >= 13 {
        return h;
    }
    if let Some(a) = ap {
        if a.starts_with('p') {
            return if h == 12 { 12 } else { h + 12 };
        }
        if a.starts_with('a') {
            return if h == 12 { 0 } else { h };
        }
    }
    if let Some(p) = period {
        return match p {
            "tarde" | "noche" => if h == 12 { 12 } else { h + 12 },
            "manana" => if h == 12 { 0 } else { h },
            _ => h,
        };
    }
    if global_pm && h < 12 {
        return h + 12;
    }
    if global_am {
        return if h == 12 { 0 } else { h };
    }
    // University hours heuristic: 1..=5 without AM/PM -> afternoon (13:00..=17:00)
    if (1..=5).contains(&h) {
        h + 12
    } else {
        h
    }
}

fn disambiguate_range_hours(
    h1: i32,
    ap1: Option<&str>,
    h2: i32,
    ap2: Option<&str>,
    period: Option<&str>,
    global_am: bool,
    global_pm: bool,
) -> (i32, i32) {
    let eh = disambiguate_single_hour(h2, ap2, period, global_am, global_pm);
    let mut sh = if ap1.is_some() || h1 >= 13 {
        disambiguate_single_hour(h1, ap1, None, global_am, global_pm)
    } else if let Some(p) = period {
        match p {
            "tarde" | "noche" if h1 < 12 && h1 <= h2 => h1 + 12,
            "manana" => if h1 == 12 { 0 } else { h1 },
            _ => disambiguate_single_hour(h1, None, None, global_am, global_pm),
        }
    } else if let Some(a2) = ap2 {
        if a2.starts_with('p') && h1 < 12 && h1 <= h2 {
            h1 + 12
        } else {
            disambiguate_single_hour(h1, None, None, global_am, global_pm)
        }
    } else if global_pm && h1 < 12 && h1 <= h2 {
        h1 + 12
    } else if (1..=5).contains(&h1) && !global_am {
        h1 + 12
    } else {
        h1
    };

    // Handle spans crossing noon like "11 a 1" -> 11:00 to 13:00
    if sh >= 13 && sh > eh {
        sh -= 12;
    }
    (sh.clamp(0, 23), eh.clamp(0, 23))
}

fn fmt_mins(total: i32) -> String {
    let clamped = total.clamp(0, 23 * 60 + 59);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

fn extract_location(original: &str, norm: &str) -> String {
    // Virtual platforms
    for (needle, label) in [
        ("zoom", "Virtual (Zoom)"),
        ("teams", "Virtual (Microsoft Teams)"),
        ("meet", "Virtual (Google Meet)"),
        ("discord", "Virtual (Discord)"),
        ("virtual", "Modalidad Virtual"),
        ("remoto", "Modalidad Virtual"),
    ] {
        if Regex::new(&format!(r"\b{needle}\b")).unwrap().is_match(norm) {
            return label.to_string();
        }
    }

    // Physical rooms / buildings: "en el edificio 67 salón 302", "en el salón 302", "en el lab 404", "aula B-201"
    let loc_re = Regex::new(
        r"(?i)\b(?:en\s+(?:el\s+|la\s+)?)(edificio\s+[A-Za-z0-9\-]+(?:\s*(?:,|·|-)?\s*(?:sal[oó]n|aula|lab(?:oratorio)?)\s*[A-Za-z0-9\-]+)?|(?:sal[oó]n|aula|laboratorio|lab|auditorio|bloque|torre|piso|sala|biblioteca)(?:\s+[A-Za-z0-9\-]+){0,3})",
    )
    .unwrap();
    if let Some(cap) = loc_re.captures(original) {
        let loc = cap[1]
            .trim()
            .trim_end_matches(|c: char| c == ',' || c == '.' || c == ';');
        if !loc.is_empty() {
            return capitalize_first(loc);
        }
    }

    let standalone_re = Regex::new(
        r"(?i)\b((?:sal[oó]n|aula|laboratorio|lab|edificio|auditorio)\s+[A-Za-z0-9\-]+(?:\s+[A-Za-z0-9\-]+)?)",
    )
    .unwrap();
    if let Some(cap) = standalone_re.captures(original) {
        return capitalize_first(cap[1].trim());
    }

    String::new()
}

fn extract_weight_percent(norm: &str) -> Option<f64> {
    let re = Regex::new(r"\b(?:vale|pesa|porcentaje|del|de)?\s*(\d{1,2}(?:\.\d+)?)\s*(?:%|por\s+ciento\b)")
        .unwrap();
    re.captures(norm)
        .and_then(|c| c[1].parse::<f64>().ok())
        .filter(|&w| w > 0.0 && w <= 100.0)
}

fn extract_custom_reminder(norm: &str) -> Option<i32> {
    let re = Regex::new(
        r"\b(?:recuerdame|avisame|notificame|alerta)\s+(\d{1,2})\s+(minutos?|mins?|horas?|hrs?|dias?)\s+antes\b",
    )
    .unwrap();
    let cap = re.captures(norm)?;
    let val: i32 = cap[1].parse().ok()?;
    let unit = &cap[2];
    if unit.starts_with("min") {
        Some(val)
    } else if unit.starts_with('h') {
        Some(val * 60)
    } else if unit.starts_with('d') {
        Some(val * 1440)
    } else {
        None
    }
}

fn match_existing_course<'a>(norm: &str, courses: &'a [Course]) -> Option<&'a Course> {
    let mut best: Option<(&'a Course, f32)> = None;

    for course in courses {
        let cname = normalize_key(&course.name);
        if cname.is_empty() {
            continue;
        }
        // Direct substring match (highest priority)
        if norm.contains(&cname) {
            let score = 1.0 + (cname.len() as f32 / 100.0);
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((course, score));
            }
            continue;
        }
        // Course code match
        if !course.code.is_empty() && norm.contains(&normalize_key(&course.code)) {
            let score = 0.95;
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((course, score));
            }
            continue;
        }
        // Significant token overlap (ignore short stopwords like "de", "y", "la")
        let tokens: Vec<&str> = cname
            .split_whitespace()
            .filter(|t| t.len() >= 4 && !matches!(*t, "para" | "intro" | "curso"))
            .collect();
        if tokens.is_empty() {
            continue;
        }
        let matched = tokens.iter().filter(|t| norm.contains(**t)).count();
        let ratio = matched as f32 / tokens.len() as f32;
        if matched >= 1 && (ratio >= 0.5 || (tokens.len() == 1 && matched == 1)) {
            let score = 0.55 + ratio * 0.35;
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((course, score));
            }
        }
    }

    best.map(|(c, _)| c)
}

fn infer_subject_from_text(original: &str) -> String {
    // Try capturing after "parcial de ...", "examen de ...", "clase de ...", "taller de ...", "entrega de ..."
    let re = Regex::new(
        r"(?i)\b(?:parcial|examen|quiz|qu[ií]z|evaluaci[oó]n|entrega|taller|tarea|proyecto|laboratorio|lab|sustentaci[oó]n|exposici[oó]n|tutor[ií]a|monitor[ií]a|clase|reuni[oó]n(?:\s+de\s+estudio)?)\s+(?:final\s+)?(?:(?:de|del)\s+(?:proyecto|laboratorio|lab|taller|informe|ensayo|trabajo)\s+)?(?:de|del|sobre)\s+(.+)",
    )
    .unwrap();

    if let Some(cap) = re.captures(original) {
        let tail = cap[1].trim();
        let cut_re = Regex::new(
            r"(?i)\s+(?:de\s+\d|desde\s+\d|a\s+las?\s+\d|\d{1,2}\s*[-–a]\s*\d{1,2}|en\s+(?:el|la)\s+(?:sal[oó]n|aula|edificio|lab|auditorio|virtual)|virtual|por\s+zoom|el\s+(?:lunes|martes|mi[eé]rcoles|jueves|viernes|s[aá]bado|domingo|\d)|ma[nñ]ana|hoy|vale\s+\d|recu[eé]rdame|av[ií]same|,|\.)",
        )
        .unwrap();
        let subject = if let Some(m) = cut_re.find(tail) {
            &tail[..m.start()]
        } else {
            tail
        };
        let cleaned = subject
            .trim()
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .trim_end_matches(|c: char| !c.is_alphanumeric());
        if cleaned.len() >= 3 {
            return smart_title_case(cleaned);
        }
    }
    String::new()
}

fn build_clean_title(
    original: &str,
    category: &str,
    category_label: &str,
    course_name: &str,
) -> String {
    let prefix = match category {
        "parcial" => {
            if normalize_key(original).contains("final") {
                "Parcial Final"
            } else {
                "Parcial"
            }
        }
        "quiz" => "Quiz",
        "entrega" => {
            let n = normalize_key(original);
            if n.contains("laboratorio") || n.contains("lab ") {
                "Entrega de Laboratorio"
            } else if n.contains("proyecto") {
                "Entrega de Proyecto"
            } else if n.contains("taller") {
                "Entrega de Taller"
            } else {
                "Entrega"
            }
        }
        "sustentacion" => "Sustentación",
        "tutoria" => "Tutoría",
        "reunion" => "Reunión de Estudio",
        "clase" => "Clase",
        _ => category_label,
    };

    if !course_name.is_empty() {
        return format!("{prefix} de {course_name}");
    }

    // Fallback: clean filler phrases from original
    let clean = Regex::new(
        r"(?i)\b(tengo|hay|recu[eé]rdame|organiza|agenda|agendar|programar|pon|agrega|anota|un|una|el\s+(?:lunes|martes|mi[eé]rcoles|jueves|viernes|s[aá]bado|domingo)|ma[nñ]ana|hoy|de\s+\d{1,2}(?::\d{2})?\s*(?:a|-)\s*\d{1,2}(?::\d{2})?(?:\s*(?:am|pm))?|a\s+las?\s+\d{1,2}(?::\d{2})?(?:\s*(?:am|pm))?)\b",
    )
    .unwrap()
    .replace_all(original, " ")
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ");

    if clean.len() >= 4 {
        capitalize_first(&clean)
    } else if !original.is_empty() {
        capitalize_first(original)
    } else {
        "Evento Académico".into()
    }
}

fn spanish_month_to_num(m: &str) -> u32 {
    match m {
        "enero" => 1,
        "febrero" => 2,
        "marzo" => 3,
        "abril" => 4,
        "mayo" => 5,
        "junio" => 6,
        "julio" => 7,
        "agosto" => 8,
        "septiembre" | "setiembre" => 9,
        "octubre" => 10,
        "noviembre" => 11,
        "diciembre" => 12,
        _ => 1,
    }
}

pub fn format_date_es(date: NaiveDate) -> String {
    let m = match date.month() {
        1 => "ene",
        2 => "feb",
        3 => "mar",
        4 => "abr",
        5 => "may",
        6 => "jun",
        7 => "jul",
        8 => "ago",
        9 => "sep",
        10 => "oct",
        11 => "nov",
        12 => "dic",
        _ => "",
    };
    format!("{} {} {}", date.day(), m, date.year())
}

fn format_reminder_es(mins: i32) -> String {
    if mins >= 1440 {
        format!("{} día(s) antes", mins / 1440)
    } else if mins >= 60 && mins % 60 == 0 {
        format!("{} hora(s) antes", mins / 60)
    } else {
        format!("{mins} min antes")
    }
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn smart_title_case(s: &str) -> String {
    let minor = ["de", "del", "la", "las", "el", "los", "y", "e", "en", "para", "con", "a"];
    s.split_whitespace()
        .enumerate()
        .map(|(idx, word)| {
            let low = word.to_lowercase();
            if idx > 0 && minor.contains(&low.as_str()) {
                low
            } else {
                capitalize_first(word)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_courses() -> Vec<Course> {
        vec![
            Course {
                id: "c-calc".into(),
                semester_id: "s1".into(),
                code: "MAT-1210".into(),
                name: "Cálculo Diferencial".into(),
                professor: "Dr. Mora".into(),
                room: "ED67-302".into(),
                credits: 4.0,
                color: "#1E4D6B".into(),
                absences: 0,
                max_absences: 10,
                target_grade: 4.3,
                notes_summary: String::new(),
                created_at: String::new(),
            },
            Course {
                id: "c-ed".into(),
                semester_id: "s1".into(),
                code: "ISIS-1221".into(),
                name: "Estructuras de Datos".into(),
                professor: "Ing. Pardo".into(),
                room: "Lab 404".into(),
                credits: 3.0,
                color: "#2D6A4F".into(),
                absences: 0,
                max_absences: 8,
                target_grade: 4.5,
                notes_summary: String::new(),
                created_at: String::new(),
            },
            Course {
                id: "c-fis".into(),
                semester_id: "s1".into(),
                code: "FIS-1102".into(),
                name: "Física Mecánica".into(),
                professor: "Dra. Mejía".into(),
                room: "ED52-205".into(),
                credits: 4.0,
                color: "#C84B31".into(),
                absences: 0,
                max_absences: 10,
                target_grade: 4.0,
                notes_summary: String::new(),
                created_at: String::new(),
            },
        ]
    }

    fn empty_links() -> CalendarSyncLinks {
        CalendarSyncLinks {
            ics_download_url: String::new(),
            google_calendar_url: String::new(),
            outlook_calendar_url: String::new(),
            webcal_url: String::new(),
            qr_svg: None,
        }
    }

    #[test]
    fn parses_exact_user_prompt_example() {
        // Reference: Monday 2026-03-02 -> Tuesday is 2026-03-03
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "El martes tengo un parcial de Calculo Diferencial de 9-11",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.event_date, "2026-03-03");
        assert_eq!(res.start_time, "09:00");
        assert_eq!(res.end_time, "11:00");
        assert_eq!(res.category, "parcial");
        assert_eq!(res.course_id.as_deref(), Some("c-calc"));
        assert_eq!(res.course_name, "Cálculo Diferencial");
        assert_eq!(res.title, "Parcial de Cálculo Diferencial");
        assert_eq!(res.priority, "alta");
    }

    #[test]
    fn parses_afternoon_university_hours_and_room_and_weight() {
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "El 15 de mayo tengo parcial final de Fisica Mecanica de 2 a 4 en el edificio 52 salon 205, vale 30%",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.event_date, "2026-05-15");
        assert_eq!(res.start_time, "14:00");
        assert_eq!(res.end_time, "16:00");
        assert_eq!(res.course_id.as_deref(), Some("c-fis"));
        assert_eq!(res.weight_percent, Some(30.0));
        assert!(res.location.to_lowercase().contains("edificio 52"));
    }

    #[test]
    fn parses_recurrence_and_spelled_hours() {
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "Todos los lunes y miercoles tutoria de Estructuras de Datos de cuatro a cinco y media de la tarde",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.recurrence_rule.as_deref(), Some("FREQ=WEEKLY;BYDAY=MO,WE"));
        assert_eq!(res.start_time, "16:00");
        assert_eq!(res.end_time, "17:30");
        assert_eq!(res.category, "tutoria");
        assert_eq!(res.course_id.as_deref(), Some("c-ed"));
    }

    #[test]
    fn distinguishes_morning_phrase_from_tomorrow() {
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "El jueves quiz de Calculo Diferencial a las 8 y media de la mañana, recuérdame 45 minutos antes",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.event_date, "2026-03-05"); // Thursday, NOT tomorrow (Tue)
        assert_eq!(res.start_time, "08:30");
        assert_eq!(res.end_time, "09:30");
        assert!(res.reminder_minutes.contains(&45));
    }

    #[test]
    fn handles_unknown_subject_and_virtual_location() {
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "Mañana entrega de proyecto de Inteligencia Artificial a las 5 pm por Zoom",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.event_date, "2026-03-03");
        assert_eq!(res.start_time, "17:00");
        assert_eq!(res.location, "Virtual (Zoom)");
        assert_eq!(res.course_name, "Inteligencia Artificial");
    }

    #[test]
    fn handles_crossing_noon_range() {
        let courses = sample_courses();
        let ctx = NlpContext {
            reference_date: NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
            courses: &courses,
        };
        let res = parse_spanish_voice_event(
            "Hoy clase de Estructuras de Datos de 11 a 1",
            &ctx,
            vec![],
            empty_links(),
        );
        assert_eq!(res.event_date, "2026-03-02");
        assert_eq!(res.start_time, "11:00");
        assert_eq!(res.end_time, "13:00");
    }
}
