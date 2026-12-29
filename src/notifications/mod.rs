use std::time::Duration as StdDuration;

use chrono::{Datelike, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use tokio::sync::broadcast;
use tracing::warn;

use crate::db::Database;
use crate::models::{parse_hhmm_to_minutes, NotificationItem};

/// Spawns a background Tokio notification engine that evaluates upcoming
/// classes, exams, and task deadlines every 30 seconds, persists deduplicated
/// notifications in SQLite, and pushes live events to SSE subscribers.
pub fn spawn_notification_scheduler(
    db: Database,
    tx: broadcast::Sender<NotificationItem>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(StdDuration::from_secs(30));
        loop {
            interval.tick().await;
            if let Err(err) = evaluate_upcoming_notifications(&db, &tx) {
                warn!("Error evaluando notificaciones: {err}");
            }
        }
    })
}

pub fn evaluate_upcoming_notifications(
    db: &Database,
    tx: &broadcast::Sender<NotificationItem>,
) -> crate::error::AppResult<usize> {
    let prefs = db.get_notification_prefs()?;
    if !prefs.enabled {
        return Ok(0);
    }

    let tz: Tz = prefs
        .timezone
        .parse()
        .unwrap_or(chrono_tz::America::Bogota);
    let local_now = Utc::now().with_timezone(&tz);
    let now_mins = (local_now.hour() * 60 + local_now.minute()) as i32;

    if is_in_quiet_hours(
        now_mins,
        prefs.quiet_hours_start.as_deref(),
        prefs.quiet_hours_end.as_deref(),
    ) {
        return Ok(0);
    }

    let today = local_now.date_naive();
    let today_str = today.format("%Y-%m-%d").to_string();
    let weekday = today.weekday().number_from_monday() as u8;
    let mut fired = 0usize;

    // 1. Check today's scheduled classes
    for block in db.list_schedule_blocks(None)? {
        if block.day_of_week != weekday {
            continue;
        }
        let Some(start_m) = parse_hhmm_to_minutes(&block.start_time) else {
            continue;
        };
        let delta = start_m - now_mins;
        for &lead in &prefs.class_lead_minutes {
            if delta <= lead && delta > (lead - 2).max(-1) {
                let dedup = format!("class:{}:{}:{}", block.id, today_str, lead);
                let room_suffix = if block.room.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", block.room)
                };
                let title = format!("Clase en {lead} min: {}", block.title);
                let body = format!(
                    "{} – {}{}",
                    block.start_time, block.end_time, room_suffix
                );
                if let Some(item) = db.insert_notification_if_new(
                    &dedup,
                    "class",
                    &title,
                    &body,
                    &format!("{today_str} {}", block.start_time),
                    lead,
                    Some(&block.id),
                )? {
                    let _ = tx.send(item);
                    fired += 1;
                }
            }
        }
    }

    // 2. Check upcoming academic events (parciales, quizzes, voice events)
    for ev in db.list_events(None)? {
        if ev.completed {
            continue;
        }
        let Ok(ev_date) = NaiveDate::parse_from_str(&ev.event_date, "%Y-%m-%d") else {
            continue;
        };
        let Some(start_m) = parse_hhmm_to_minutes(&ev.start_time) else {
            continue;
        };
        let day_diff = (ev_date - today).num_days();
        if !(-1..=2).contains(&day_diff) {
            continue;
        }
        let delta_mins = (day_diff * 1440) + (start_m - now_mins) as i64;
        let leads = if ev.reminder_minutes.is_empty() {
            &prefs.exam_lead_minutes
        } else {
            &ev.reminder_minutes
        };
        for &lead in leads {
            let lead64 = lead as i64;
            if delta_mins <= lead64 && delta_mins > (lead64 - 5).max(-1) {
                let dedup = format!("event:{}:{}", ev.id, lead);
                let lead_text = if lead >= 1440 {
                    format!("en {} día(s)", lead / 1440)
                } else if lead >= 60 {
                    format!("en {} hora(s)", lead / 60)
                } else {
                    format!("en {lead} min")
                };
                let title = format!("{} ({lead_text})", ev.title);
                let body = format!(
                    "{} · {}–{}{}",
                    ev.event_date,
                    ev.start_time,
                    ev.end_time,
                    if ev.location.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", ev.location)
                    }
                );
                if let Some(item) = db.insert_notification_if_new(
                    &dedup,
                    "exam",
                    &title,
                    &body,
                    &format!("{} {}", ev.event_date, ev.start_time),
                    lead,
                    Some(&ev.id),
                )? {
                    let _ = tx.send(item);
                    fired += 1;
                }
            }
        }
    }

    // 3. Check pending tasks with due dates
    for task in db.list_tasks(None)? {
        if task.status == "done" {
            continue;
        }
        let Some(ref due_str) = task.due_date else { continue };
        let Ok(due_date) = NaiveDate::parse_from_str(due_str, "%Y-%m-%d") else {
            continue;
        };
        let due_mins = task
            .due_time
            .as_deref()
            .and_then(parse_hhmm_to_minutes)
            .unwrap_or(18 * 60);
        let day_diff = (due_date - today).num_days();
        if !(0..=2).contains(&day_diff) {
            continue;
        }
        let delta_mins = (day_diff * 1440) + (due_mins - now_mins) as i64;
        for &lead in &prefs.task_lead_minutes {
            let lead64 = lead as i64;
            if delta_mins <= lead64 && delta_mins > (lead64 - 5).max(-1) {
                let dedup = format!("task:{}:{}", task.id, lead);
                let title = format!("Entrega próxima: {}", task.title);
                let body = format!(
                    "{} · Vence {} {}",
                    if task.course_name.is_empty() {
                        "Tarea académica"
                    } else {
                        &task.course_name
                    },
                    due_str,
                    task.due_time.as_deref().unwrap_or("")
                );
                if let Some(item) = db.insert_notification_if_new(
                    &dedup,
                    "task",
                    &title,
                    &body,
                    due_str,
                    lead,
                    Some(&task.id),
                )? {
                    let _ = tx.send(item);
                    fired += 1;
                }
            }
        }
    }

    Ok(fired)
}

fn is_in_quiet_hours(now_mins: i32, start: Option<&str>, end: Option<&str>) -> bool {
    let (Some(s), Some(e)) = (
        start.and_then(parse_hhmm_to_minutes),
        end.and_then(parse_hhmm_to_minutes),
    ) else {
        return false;
    };
    if s < e {
        now_mins >= s && now_mins < e
    } else {
        // Overnight quiet hours e.g. 22:30 -> 06:30
        now_mins >= s || now_mins < e
    }
}
