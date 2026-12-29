use chrono::{Datelike, Duration, NaiveDate, Utc};
use qrcode::{render::svg, QrCode};

use crate::models::{
    weekday_ical_byday, AcademicEvent, AcademicTask, CalendarSyncLinks, ScheduleBlock, Semester,
};

pub fn render_qr_svg(content: &str) -> Option<String> {
    let code = QrCode::new(content.as_bytes()).ok()?;
    let image = code
        .render::<svg::Color>()
        .min_dimensions(180, 180)
        .dark_color(svg::Color("#181715"))
        .light_color(svg::Color("#FFFFFF"))
        .quiet_zone(true)
        .build();
    Some(image)
}

pub fn build_event_sync_links(
    base_url: &str,
    feed_token: &str,
    event_id: Option<&str>,
    title: &str,
    event_date: &str,
    start_time: &str,
    end_time: &str,
    location: &str,
    description: &str,
    timezone: &str,
) -> CalendarSyncLinks {
    let clean_base = base_url.trim_end_matches('/');
    let webcal_host = clean_base
        .strip_prefix("https://")
        .or_else(|| clean_base.strip_prefix("http://"))
        .unwrap_or(clean_base);

    let ics_download_url = match event_id {
        Some(id) => format!("{clean_base}/api/calendar/event/{id}.ics"),
        None => format!(
            "{clean_base}/api/calendar/adhoc.ics?title={}&date={}&start={}&end={}&location={}&tz={}",
            urlencoding::encode(title),
            urlencoding::encode(event_date),
            urlencoding::encode(start_time),
            urlencoding::encode(end_time),
            urlencoding::encode(location),
            urlencoding::encode(timezone),
        ),
    };

    let d_compact = event_date.replace('-', "");
    let s_compact = format!("{}00", start_time.replace(':', ""));
    let e_compact = format!("{}00", end_time.replace(':', ""));

    let google_calendar_url = format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={}T{}/{}T{}&details={}&location={}&ctz={}",
        urlencoding::encode(title),
        d_compact,
        s_compact,
        d_compact,
        e_compact,
        urlencoding::encode(description),
        urlencoding::encode(location),
        urlencoding::encode(timezone),
    );

    let outlook_calendar_url = format!(
        "https://outlook.live.com/calendar/0/deeplink/compose?path=/calendar/action/compose&rru=addevent&subject={}&startdt={}T{}:00&enddt={}T{}:00&body={}&location={}",
        urlencoding::encode(title),
        event_date,
        start_time,
        event_date,
        end_time,
        urlencoding::encode(description),
        urlencoding::encode(location),
    );

    let webcal_url = format!("webcal://{webcal_host}/api/calendar/feed/{feed_token}.ics");
    let qr_svg = render_qr_svg(&ics_download_url);

    CalendarSyncLinks {
        ics_download_url,
        google_calendar_url,
        outlook_calendar_url,
        webcal_url,
        qr_svg,
    }
}

pub fn generate_event_ics(ev: &AcademicEvent, timezone: &str) -> String {
    let mut lines = calendar_header("Ateneo · Evento Académico", timezone);
    append_event_vevent(&mut lines, ev, timezone);
    lines.push("END:VCALENDAR".into());
    finalize_ics(lines)
}

pub fn generate_adhoc_event_ics(
    title: &str,
    event_date: &str,
    start_time: &str,
    end_time: &str,
    location: &str,
    description: &str,
    timezone: &str,
    reminders: &[i32],
) -> String {
    let ev = AcademicEvent {
        id: format!("adhoc-{}", event_date),
        semester_id: String::new(),
        course_id: None,
        title: title.to_string(),
        course_name: String::new(),
        category: "parcial".into(),
        event_date: event_date.to_string(),
        start_time: start_time.to_string(),
        end_time: end_time.to_string(),
        location: location.to_string(),
        description: description.to_string(),
        priority: "alta".into(),
        recurrence_rule: None,
        reminder_minutes: if reminders.is_empty() {
            vec![1440, 120, 30]
        } else {
            reminders.to_vec()
        },
        weight_percent: None,
        source: "voice".into(),
        original_transcript: None,
        audio_url: None,
        completed: false,
        color: "#C84B31".into(),
        created_at: Utc::now().to_rfc3339(),
    };
    generate_event_ics(&ev, timezone)
}

pub fn generate_full_calendar_ics(
    semester: &Semester,
    blocks: &[ScheduleBlock],
    events: &[AcademicEvent],
    tasks: &[AcademicTask],
    timezone: &str,
) -> String {
    let cal_name = format!("Ateneo · {}", semester.name);
    let mut lines = calendar_header(&cal_name, timezone);

    let sem_start = NaiveDate::parse_from_str(&semester.start_date, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());
    let sem_end = NaiveDate::parse_from_str(&semester.end_date, "%Y-%m-%d")
        .unwrap_or_else(|_| sem_start + Duration::days(120));
    let until_str = format!("{}T235959Z", sem_end.format("%Y%m%d"));
    let dtstamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();

    // 1. Recurring weekly classes
    for b in blocks {
        let first_date = first_weekday_on_or_after(sem_start, b.day_of_week);
        let d_str = first_date.format("%Y%m%d");
        let st = format!("{}00", b.start_time.replace(':', ""));
        let et = format!("{}00", b.end_time.replace(':', ""));
        let summary = if b.course_code.is_empty() {
            b.title.clone()
        } else {
            format!("{} ({})", b.title, b.course_code)
        };
        let mut desc = format!("Tipo: {}", b.block_type);
        if !b.professor.is_empty() {
            desc.push_str(&format!("\nDocente: {}", b.professor));
        }
        if !b.notes.is_empty() {
            desc.push_str(&format!("\n{}", b.notes));
        }

        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:class-{}@ateneo.local", b.id));
        lines.push(format!("DTSTAMP:{dtstamp}"));
        lines.push(format!("DTSTART;TZID={timezone}:{d_str}T{st}"));
        lines.push(format!("DTEND;TZID={timezone}:{d_str}T{et}"));
        lines.push(format!(
            "RRULE:FREQ=WEEKLY;BYDAY={};UNTIL={until_str}",
            weekday_ical_byday(b.day_of_week)
        ));
        lines.push(format!("SUMMARY:{}", escape_ics(&summary)));
        if !b.room.is_empty() {
            lines.push(format!("LOCATION:{}", escape_ics(&b.room)));
        }
        lines.push(format!("DESCRIPTION:{}", escape_ics(&desc)));
        lines.push("CATEGORIES:CLASE,ATENEO".into());
        lines.push("STATUS:CONFIRMED".into());
        append_valarm(&mut lines, 15, &summary);
        lines.push("END:VEVENT".into());
    }

    // 2. Academic events (parciales, quizzes, voice events, etc.)
    for ev in events {
        append_event_vevent(&mut lines, ev, timezone);
    }

    // 3. Pending tasks with due dates
    for t in tasks {
        if t.status == "done" {
            continue;
        }
        let Some(ref due_date) = t.due_date else { continue };
        let d_str = due_date.replace('-', "");
        let due_t = t.due_time.as_deref().unwrap_or("18:00");
        let st = format!("{}00", due_t.replace(':', ""));
        let summary = if t.course_name.is_empty() {
            format!("Entrega: {}", t.title)
        } else {
            format!("Entrega [{}]: {}", t.course_name, t.title)
        };
        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:task-{}@ateneo.local", t.id));
        lines.push(format!("DTSTAMP:{dtstamp}"));
        lines.push(format!("DTSTART;TZID={timezone}:{d_str}T{st}"));
        lines.push("DURATION:PT30M".into());
        lines.push(format!("SUMMARY:{}", escape_ics(&summary)));
        if !t.description.is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape_ics(&t.description)));
        }
        lines.push("CATEGORIES:TAREA,ATENEO".into());
        append_valarm(&mut lines, 1440, &summary);
        append_valarm(&mut lines, 120, &summary);
        lines.push("END:VEVENT".into());
    }

    lines.push("END:VCALENDAR".into());
    finalize_ics(lines)
}

fn calendar_header(cal_name: &str, timezone: &str) -> Vec<String> {
    let mut lines = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Ateneo//Sistema Academico Personal 1.0//ES".into(),
        "CALSCALE:GREGORIAN".into(),
        "METHOD:PUBLISH".into(),
        format!("X-WR-CALNAME:{}", escape_ics(cal_name)),
        format!("X-WR-TIMEZONE:{timezone}"),
        "REFRESH-INTERVAL;VALUE=DURATION:PT15M".into(),
        "X-PUBLISHED-TTL:PT15M".into(),
    ];

    if timezone == "America/Bogota" {
        lines.extend([
            "BEGIN:VTIMEZONE".into(),
            "TZID:America/Bogota".into(),
            "X-LIC-LOCATION:America/Bogota".into(),
            "BEGIN:STANDARD".into(),
            "TZOFFSETFROM:-0500".into(),
            "TZOFFSETTO:-0500".into(),
            "TZNAME:COT".into(),
            "DTSTART:19700101T000000".into(),
            "END:STANDARD".into(),
            "END:VTIMEZONE".into(),
        ]);
    }

    lines
}

fn append_event_vevent(lines: &mut Vec<String>, ev: &AcademicEvent, timezone: &str) {
    let dtstamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let d_str = ev.event_date.replace('-', "");
    let st = format!("{}00", ev.start_time.replace(':', ""));
    let et = format!("{}00", ev.end_time.replace(':', ""));

    let mut desc_parts = Vec::new();
    if !ev.course_name.is_empty() {
        desc_parts.push(format!("Materia: {}", ev.course_name));
    }
    if let Some(w) = ev.weight_percent {
        desc_parts.push(format!("Porcentaje de nota: {w:.0}%"));
    }
    if !ev.description.is_empty() {
        desc_parts.push(ev.description.clone());
    }
    if let Some(ref tr) = ev.original_transcript {
        desc_parts.push(format!("Nota de voz: \"{tr}\""));
    }

    lines.push("BEGIN:VEVENT".into());
    lines.push(format!("UID:event-{}@ateneo.local", ev.id));
    lines.push(format!("DTSTAMP:{dtstamp}"));
    lines.push(format!("DTSTART;TZID={timezone}:{d_str}T{st}"));
    lines.push(format!("DTEND;TZID={timezone}:{d_str}T{et}"));
    if let Some(ref rr) = ev.recurrence_rule {
        if !rr.trim().is_empty() {
            lines.push(format!("RRULE:{}", rr.trim()));
        }
    }
    lines.push(format!("SUMMARY:{}", escape_ics(&ev.title)));
    if !ev.location.is_empty() {
        lines.push(format!("LOCATION:{}", escape_ics(&ev.location)));
    }
    if !desc_parts.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape_ics(&desc_parts.join("\n"))));
    }
    lines.push(format!(
        "CATEGORIES:{},ATENEO",
        ev.category.to_uppercase()
    ));
    lines.push("STATUS:CONFIRMED".into());
    for &mins in &ev.reminder_minutes {
        if mins > 0 {
            append_valarm(lines, mins, &ev.title);
        }
    }
    lines.push("END:VEVENT".into());
}

fn append_valarm(lines: &mut Vec<String>, minutes_before: i32, summary: &str) {
    let trigger = if minutes_before >= 1440 && minutes_before % 1440 == 0 {
        format!("-P{}D", minutes_before / 1440)
    } else if minutes_before >= 60 && minutes_before % 60 == 0 {
        format!("-PT{}H", minutes_before / 60)
    } else {
        format!("-PT{minutes_before}M")
    };
    lines.push("BEGIN:VALARM".into());
    lines.push("ACTION:DISPLAY".into());
    lines.push(format!("TRIGGER:{trigger}"));
    lines.push(format!("DESCRIPTION:Recordatorio: {}", escape_ics(summary)));
    lines.push("END:VALARM".into());
}

fn first_weekday_on_or_after(start: NaiveDate, target_wd: u8) -> NaiveDate {
    let cur = start.weekday().number_from_monday() as i64;
    let diff = (target_wd as i64 - cur).rem_euclid(7);
    start + Duration::days(diff)
}

fn escape_ics(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// RFC 5545 Section 3.1: fold lines longer than 75 octets with CRLF + single space
fn fold_ical_line(line: &str) -> String {
    if line.len() <= 75 {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + 16);
    let mut current_bytes = 0usize;
    for ch in line.chars() {
        let ch_len = ch.len_utf8();
        if current_bytes + ch_len > 74 {
            out.push_str("\r\n ");
            current_bytes = 1;
        }
        out.push(ch);
        current_bytes += ch_len;
    }
    out
}

fn finalize_ics(lines: Vec<String>) -> String {
    let mut out = lines
        .into_iter()
        .map(|l| fold_ical_line(&l))
        .collect::<Vec<_>>()
        .join("\r\n");
    out.push_str("\r\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_rfc5545_event_ics_with_alarms_and_crlf() {
        let ics = generate_adhoc_event_ics(
            "Parcial de Cálculo Diferencial",
            "2026-03-03",
            "09:00",
            "11:00",
            "Edificio 67, Salón 302",
            "Traer calculadora científica",
            "America/Bogota",
            &[1440, 120, 30],
        );
        assert!(ics.contains("BEGIN:VCALENDAR\r\n"));
        assert!(ics.contains("BEGIN:VTIMEZONE\r\n"));
        assert!(ics.contains("DTSTART;TZID=America/Bogota:20260303T090000\r\n"));
        assert!(ics.contains("DTEND;TZID=America/Bogota:20260303T110000\r\n"));
        assert!(ics.contains("LOCATION:Edificio 67\\, Salón 302\r\n"));
        assert!(ics.contains("TRIGGER:-P1D\r\n"));
        assert!(ics.contains("TRIGGER:-PT2H\r\n"));
        assert!(ics.contains("TRIGGER:-PT30M\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
    }

    #[test]
    fn generates_qr_svg_string() {
        let svg = render_qr_svg("https://example.com/api/calendar/feed/abc.ics").unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
    }
}
