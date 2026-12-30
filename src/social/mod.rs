use std::net::UdpSocket;

use chrono::{Datelike, Duration, NaiveDate};

use crate::error::{AppError, AppResult};
use crate::models::{
    parse_hhmm_to_minutes, weekday_name_es, CommonFreeSlot, Course, Friend, FriendSharePayload,
    ScheduleBlock, SharedCourseMatch, SocialMatchResponse, StudyPackPayload,
};

const FRIEND_TOKEN_PREFIX: &str = "ATENEO1:";
const PACK_TOKEN_PREFIX: &str = "ATENEOPACK1:";

// =============================================================================
// Zero-dependency URL-safe Base64 (RFC 4648 §5, no padding)
// =============================================================================

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(B64_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        }
        if i + 2 < input.len() {
            out.push(B64_TABLE[(triple & 0x3F) as usize] as char);
        }
        i += 3;
    }
    out
}

pub fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    let val = |c: u8| -> Result<u32, String> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'-' | b'+' => Ok(62),
            b'_' | b'/' => Ok(63),
            _ => Err(format!("Carácter inválido en código compartido: {}", c as char)),
        }
    };

    let mut out = Vec::with_capacity((cleaned.len() * 3) / 4);
    let mut i = 0;
    while i < cleaned.len() {
        let rem = cleaned.len() - i;
        if rem == 1 {
            return Err("Longitud Base64 inválida".into());
        }
        let v0 = val(cleaned[i])?;
        let v1 = val(cleaned[i + 1])?;
        let v2 = if rem > 2 { val(cleaned[i + 2])? } else { 0 };
        let v3 = if rem > 3 { val(cleaned[i + 3])? } else { 0 };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;

        out.push(((triple >> 16) & 0xFF) as u8);
        if rem > 2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if rem > 3 {
            out.push((triple & 0xFF) as u8);
        }
        i += 4;
    }
    Ok(out)
}

pub fn encode_friend_share_token(payload: &FriendSharePayload) -> AppResult<String> {
    let json = serde_json::to_vec(payload)
        .map_err(|e| AppError::Internal(format!("Error serializando tarjeta: {e}")))?;
    Ok(format!("{FRIEND_TOKEN_PREFIX}{}", base64url_encode(&json)))
}

pub fn decode_friend_share_token(raw: &str) -> AppResult<FriendSharePayload> {
    let trimmed = raw.trim();
    // Accept raw JSON too, or full URL containing ?import=ATENEO1:...
    if trimmed.starts_with('{') {
        return serde_json::from_str::<FriendSharePayload>(trimmed)
            .map_err(|e| AppError::BadRequest(format!("JSON de tarjeta de amigo inválido: {e}")));
    }
    let token = if let Some(idx) = trimmed.find(FRIEND_TOKEN_PREFIX) {
        let slice = &trimmed[idx + FRIEND_TOKEN_PREFIX.len()..];
        slice.split(&['&', ' ', '\n', '\r'][..]).next().unwrap_or("")
    } else {
        trimmed
    };
    let decoded = urlencoding::decode(token)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| token.to_string());
    let bytes = base64url_decode(&decoded)
        .map_err(|e| AppError::BadRequest(format!("Código de amigo inválido: {e}")))?;
    serde_json::from_slice::<FriendSharePayload>(&bytes)
        .map_err(|e| AppError::BadRequest(format!("No se pudo leer la tarjeta del amigo: {e}")))
}

pub fn encode_study_pack_token(payload: &StudyPackPayload) -> AppResult<String> {
    let json = serde_json::to_vec(payload)
        .map_err(|e| AppError::Internal(format!("Error serializando pack de estudio: {e}")))?;
    Ok(format!("{PACK_TOKEN_PREFIX}{}", base64url_encode(&json)))
}

pub fn decode_study_pack_token(raw: &str) -> AppResult<StudyPackPayload> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str::<StudyPackPayload>(trimmed)
            .map_err(|e| AppError::BadRequest(format!("JSON de pack de estudio inválido: {e}")));
    }
    let token = if let Some(idx) = trimmed.find(PACK_TOKEN_PREFIX) {
        let slice = &trimmed[idx + PACK_TOKEN_PREFIX.len()..];
        slice.split(&['&', ' ', '\n', '\r'][..]).next().unwrap_or("")
    } else {
        trimmed
    };
    let bytes = base64url_decode(token)
        .map_err(|e| AppError::BadRequest(format!("Código de pack inválido: {e}")))?;
    serde_json::from_slice::<StudyPackPayload>(&bytes)
        .map_err(|e| AppError::BadRequest(format!("Pack de estudio malformado: {e}")))
}

// =============================================================================
// Common Free Slots & Shared Courses Matcher
// =============================================================================

pub fn compute_social_match(
    my_name: &str,
    my_blocks: &[ScheduleBlock],
    my_courses: &[Course],
    selected_friends: &[Friend],
    min_minutes: i32,
    include_sunday: bool,
) -> SocialMatchResponse {
    let min_gap = min_minutes.clamp(20, 360);
    let day_start = 7 * 60; // 07:00
    let day_end = 21 * 60;  // 21:00
    let max_day = if include_sunday { 7 } else { 6 };

    let mut participant_names = vec![my_name.to_string()];
    for f in selected_friends {
        participant_names.push(f.name.clone());
    }

    let mut common_free_slots = Vec::new();
    let mut total_free_mins = 0_i32;

    for day in 1..=max_day {
        let mut busy: Vec<(i32, i32)> = Vec::new();

        for b in my_blocks.iter().filter(|b| b.day_of_week == day) {
            if let (Some(s), Some(e)) = (
                parse_hhmm_to_minutes(&b.start_time),
                parse_hhmm_to_minutes(&b.end_time),
            ) {
                if e > s {
                    busy.push((s.max(day_start), e.min(day_end)));
                }
            }
        }
        for f in selected_friends {
            for b in f.blocks.iter().filter(|b| b.day_of_week == day) {
                if let (Some(s), Some(e)) = (
                    parse_hhmm_to_minutes(&b.start_time),
                    parse_hhmm_to_minutes(&b.end_time),
                ) {
                    if e > s {
                        busy.push((s.max(day_start), e.min(day_end)));
                    }
                }
            }
        }

        // Merge overlapping busy intervals
        busy.sort_by_key(|&(s, e)| (s, e));
        let mut merged: Vec<(i32, i32)> = Vec::new();
        for (s, e) in busy {
            if s >= e {
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if s <= last.1 {
                    last.1 = last.1.max(e);
                    continue;
                }
            }
            merged.push((s, e));
        }

        // Extract complement free windows
        let mut cursor = day_start;
        let mut gaps = Vec::new();
        for (s, e) in merged {
            if s > cursor {
                gaps.push((cursor, s));
            }
            cursor = cursor.max(e);
        }
        if cursor < day_end {
            gaps.push((cursor, day_end));
        }

        for (gs, ge) in gaps {
            let dur = ge - gs;
            if dur < min_gap {
                continue;
            }
            total_free_mins += dur;
            let (kind, label, score) = classify_free_window(gs, ge, dur, day);
            common_free_slots.push(CommonFreeSlot {
                day_of_week: day,
                day_name: weekday_name_es(day).into(),
                start_time: minutes_to_hhmm(gs),
                end_time: minutes_to_hhmm(ge),
                duration_minutes: dur,
                kind: kind.into(),
                label: label.into(),
                score,
                participant_names: participant_names.clone(),
            });
        }
    }

    let mut top_recommendations = common_free_slots.clone();
    top_recommendations.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.day_of_week.cmp(&b.day_of_week)));
    top_recommendations.truncate(6);

    // Detect shared courses & exact same-time classes
    let shared_courses = find_shared_courses(my_blocks, my_courses, selected_friends);

    SocialMatchResponse {
        selected_friends: selected_friends.to_vec(),
        common_free_slots,
        top_recommendations,
        shared_courses,
        total_common_free_hours: ((total_free_mins as f64 / 60.0) * 10.0).round() / 10.0,
    }
}

fn classify_free_window(start: i32, end: i32, dur: i32, day: u8) -> (&'static str, &'static str, i32) {
    let lunch_overlap = end.min(14 * 60 + 30) - start.max(11 * 60 + 30);
    let weekday_bonus = if day <= 5 { 15 } else { 0 };
    if lunch_overlap >= 45 && start >= 11 * 60 && start <= 13 * 60 + 30 {
        return ("almuerzo", "Ideal para almorzar juntos", 92 + weekday_bonus);
    }
    if dur >= 90 && start >= 8 * 60 && end <= 19 * 60 + 30 {
        let bonus = if (90..=180).contains(&dur) { 10 } else { 4 };
        return ("estudio", "Ventana ideal para estudiar o trabajar en proyecto", 85 + weekday_bonus + bonus);
    }
    if dur >= 90 {
        return ("estudio", "Bloque amplio disponible", 72 + weekday_bonus);
    }
    ("cafe", "Pausa para café o repaso rápido", 64 + weekday_bonus)
}

fn find_shared_courses(
    my_blocks: &[ScheduleBlock],
    my_courses: &[Course],
    friends: &[Friend],
) -> Vec<SharedCourseMatch> {
    let mut matches = Vec::new();
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();

    for f in friends {
        for fb in &f.blocks {
            let f_title_key = norm_key(&fb.title);
            let f_code_key = norm_key(&fb.course_code);

            // Check exact slot match first
            let mut matched_same_slot: Option<&ScheduleBlock> = None;
            let mut matched_any_block: Option<&ScheduleBlock> = None;

            for mb in my_blocks {
                let m_title_key = norm_key(&mb.title);
                let m_code_key = norm_key(&mb.course_code);
                let same_subject = (!f_code_key.is_empty() && f_code_key == m_code_key)
                    || titles_match(&f_title_key, &m_title_key);
                if same_subject {
                    matched_any_block = Some(mb);
                    if mb.day_of_week == fb.day_of_week
                        && mb.start_time == fb.start_time
                        && mb.end_time == fb.end_time
                    {
                        matched_same_slot = Some(mb);
                        break;
                    }
                }
            }

            // Or matched against courses list even without block
            let matched_course = my_courses.iter().find(|c| {
                (!f_code_key.is_empty() && norm_key(&c.code) == f_code_key)
                    || titles_match(&f_title_key, &norm_key(&c.name))
            });

            if let Some(mb) = matched_same_slot {
                let key = (f.id.clone(), norm_key(&mb.title));
                if seen.insert(key) {
                    matches.push(SharedCourseMatch {
                        friend_id: f.id.clone(),
                        friend_name: f.name.clone(),
                        friend_color: f.avatar_color.clone(),
                        course_name: mb.title.clone(),
                        course_code: mb.course_code.clone(),
                        same_slot: true,
                        slot_summary: format!(
                            "¡Misma clase! {} {}–{}{}",
                            weekday_name_es(mb.day_of_week),
                            mb.start_time,
                            mb.end_time,
                            if mb.room.is_empty() {
                                String::new()
                            } else {
                                format!(" · {}", mb.room)
                            }
                        ),
                    });
                }
            } else if let Some(mb) = matched_any_block {
                let key = (f.id.clone(), norm_key(&mb.title));
                if seen.insert(key) {
                    matches.push(SharedCourseMatch {
                        friend_id: f.id.clone(),
                        friend_name: f.name.clone(),
                        friend_color: f.avatar_color.clone(),
                        course_name: mb.title.clone(),
                        course_code: mb.course_code.clone(),
                        same_slot: false,
                        slot_summary: format!(
                            "Misma materia (otro grupo: {} {}–{})",
                            weekday_name_es(fb.day_of_week),
                            fb.start_time,
                            fb.end_time
                        ),
                    });
                }
            } else if let Some(mc) = matched_course {
                let key = (f.id.clone(), norm_key(&mc.name));
                if seen.insert(key) {
                    matches.push(SharedCourseMatch {
                        friend_id: f.id.clone(),
                        friend_name: f.name.clone(),
                        friend_color: f.avatar_color.clone(),
                        course_name: mc.name.clone(),
                        course_code: mc.code.clone(),
                        same_slot: false,
                        slot_summary: format!(
                            "Misma materia ({} {}–{})",
                            weekday_name_es(fb.day_of_week),
                            fb.start_time,
                            fb.end_time
                        ),
                    });
                }
            }
        }
    }

    matches.sort_by(|a, b| b.same_slot.cmp(&a.same_slot).then_with(|| a.course_name.cmp(&b.course_name)));
    matches
}

pub fn is_friend_free_at(friend: &Friend, weekday: u8, now_minutes: i32) -> bool {
    for b in &friend.blocks {
        if b.day_of_week != weekday {
            continue;
        }
        if let (Some(s), Some(e)) = (
            parse_hhmm_to_minutes(&b.start_time),
            parse_hhmm_to_minutes(&b.end_time),
        ) {
            if now_minutes >= s && now_minutes < e {
                return false;
            }
        }
    }
    friend.status != "ocupado" && friend.status != "en_clase"
}

pub fn next_date_for_weekday(today: NaiveDate, target_weekday: u8) -> NaiveDate {
    let cur = today.weekday().number_from_monday() as i64;
    let diff = (target_weekday as i64 - cur).rem_euclid(7);
    today + Duration::days(diff)
}

pub fn build_whatsapp_invite(
    title: &str,
    event_date: &str,
    start_time: &str,
    end_time: &str,
    location: &str,
    participant_names: &[String],
) -> (String, String) {
    let who = if participant_names.is_empty() {
        String::new()
    } else {
        format!("\n👥 Con: {}", participant_names.join(", "))
    };
    let place = if location.trim().is_empty() {
        String::new()
    } else {
        format!("\n📍 Lugar: {}", location.trim())
    };
    let text = format!(
        "📅 *{}*\n🗓️ {} · {} – {}{}{}\n\nCoordinado desde Ateneo ✨",
        title, event_date, start_time, end_time, place, who
    );
    let url = format!("https://wa.me/?text={}", urlencoding::encode(&text));
    (text, url)
}

pub fn detect_local_lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let addr = socket.local_addr().ok()?;
    let ip = addr.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

pub fn minutes_to_hhmm(mins: i32) -> String {
    let clamped = mins.clamp(0, 23 * 60 + 59);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

fn norm_key(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn titles_match(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    if a.len() >= 6 && b.len() >= 6 && (a.contains(b) || b.contains(a)) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FriendScheduleBlock, FriendShareBlock};

    #[test]
    fn roundtrips_friend_share_token() {
        let payload = FriendSharePayload {
            version: 1,
            name: "Valentina Rojas".into(),
            friend_code: "ATENEO-V4L9".into(),
            university: "Universidad Nacional".into(),
            major: "Ingeniería de Sistemas".into(),
            avatar_color: "#7A3B5E".into(),
            status: "disponible".into(),
            status_message: "Repasando Cálculo".into(),
            weekly_study_minutes: 210,
            streak_days: 5,
            blocks: vec![FriendShareBlock {
                title: "Cálculo Diferencial".into(),
                course_code: "MAT-1210".into(),
                day_of_week: 1,
                start_time: "07:00".into(),
                end_time: "09:00".into(),
                room: "Salón 302".into(),
                color: "#1E4D6B".into(),
            }],
        };
        let tok = encode_friend_share_token(&payload).unwrap();
        assert!(tok.starts_with("ATENEO1:"));
        let decoded = decode_friend_share_token(&tok).unwrap();
        assert_eq!(decoded.name, "Valentina Rojas");
        assert_eq!(decoded.blocks.len(), 1);
    }

    #[test]
    fn finds_common_free_slots_and_shared_courses() {
        let my_blocks = vec![
            ScheduleBlock {
                id: "b1".into(),
                semester_id: "s1".into(),
                course_id: None,
                title: "Cálculo Diferencial".into(),
                course_code: "MAT-1210".into(),
                day_of_week: 1,
                start_time: "07:00".into(),
                end_time: "09:00".into(),
                room: "Salón 302".into(),
                professor: String::new(),
                block_type: "clase".into(),
                color: "#1E4D6B".into(),
                notes: String::new(),
                created_at: String::new(),
            },
            ScheduleBlock {
                id: "b2".into(),
                semester_id: "s1".into(),
                course_id: None,
                title: "Estructuras de Datos".into(),
                course_code: "ISIS-1221".into(),
                day_of_week: 1,
                start_time: "14:00".into(),
                end_time: "16:00".into(),
                room: "Lab 404".into(),
                professor: String::new(),
                block_type: "clase".into(),
                color: "#2D6A4F".into(),
                notes: String::new(),
                created_at: String::new(),
            },
        ];

        let friend = Friend {
            id: "f1".into(),
            name: "Mateo Herrera".into(),
            friend_code: "ATENEO-M8T2".into(),
            university: String::new(),
            major: "Sistemas".into(),
            avatar_color: "#2D6A4F".into(),
            status: "disponible".into(),
            status_message: String::new(),
            weekly_study_minutes: 180,
            streak_days: 4,
            is_favorite: true,
            notes: String::new(),
            linked_user_id: None,
            linked_username: None,
            schedule_visibility: "friends".into(),
            level: 2,
            pet_id: "gato".into(),
            equipped_frame: "none".into(),
            equipped_title: "none".into(),
            blocks: vec![
                FriendScheduleBlock {
                    id: "fb1".into(),
                    friend_id: "f1".into(),
                    title: "Cálculo Diferencial".into(),
                    course_code: "MAT-1210".into(),
                    day_of_week: 1,
                    start_time: "07:00".into(),
                    end_time: "09:00".into(),
                    room: "Salón 302".into(),
                    color: "#1E4D6B".into(),
                },
                FriendScheduleBlock {
                    id: "fb2".into(),
                    friend_id: "f1".into(),
                    title: "Economía".into(),
                    course_code: "ECO-101".into(),
                    day_of_week: 1,
                    start_time: "09:00".into(),
                    end_time: "11:30".into(),
                    room: "Salón 105".into(),
                    color: "#9A6B2F".into(),
                },
            ],
            created_at: String::new(),
        };

        let result = compute_social_match("Yo", &my_blocks, &[], &[friend], 60, false);
        // Monday 11:30 - 14:00 must be a common free lunch slot!
        let mon_lunch = result
            .common_free_slots
            .iter()
            .find(|s| s.day_of_week == 1 && s.start_time == "11:30" && s.end_time == "14:00");
        assert!(mon_lunch.is_some());
        assert_eq!(mon_lunch.unwrap().kind, "almuerzo");

        // Shared course detected as same slot
        assert_eq!(result.shared_courses.len(), 1);
        assert!(result.shared_courses[0].same_slot);
    }
}
