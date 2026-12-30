use std::convert::Infallible;
use std::time::Duration;

use axum::{
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
    response::sse::{Event as SseEvent, KeepAlive, Sse},
    Json,
};
use chrono::Utc;
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::json;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use uuid::Uuid;

use crate::calendar::{build_event_sync_links, render_qr_svg};
use crate::error::{AppError, AppResult};
use crate::models::{
    AcademicAnalytics, AddRoomGoalRequest, BackupRestoreSummary, ConnectUserFriendRequest,
    CreateDeliverableRequest, CreateEventRequest, CreateFriendAssignmentRequest,
    CreateFriendBlockRequest, CreateFriendCircleRequest, CreateFriendRequest,
    CreateStudyGroupRequest, CreateStudyRoomRequest, ExportStudyPackRequest,
    ExportStudyPackResponse, Friend, FriendAssignment, FriendAssignmentResponse, FriendCircle,
    FullBackupPayload, GroupDeliverable, ImportFriendTokenRequest, ImportStudyPackRequest,
    ImportStudyPackResult, MeetupResponse, NetworkInfo, PostRoomMessageRequest,
    RespondAssignmentRequest, RoomGoal, RoomJoinRequest, RoomMessage, RoomTimerActionRequest,
    ScheduleMeetupRequest, ShareCardResponse, SocialMatchRequest, SocialMatchResponse,
    SocialOverview, StudentProfile, StudyGroup, StudyRoom, ToggleRoomGoalRequest,
    UpdateDeliverableRequest, UpdateFriendCircleRequest, UpdateFriendRequest, UpdateProfileRequest,
};
use crate::schedule_parser::{parse_raw_schedule_text, parse_uploaded_schedule};
use crate::social::{
    build_whatsapp_invite, decode_friend_share_token, decode_study_pack_token,
    detect_local_lan_ip, encode_friend_share_token, encode_study_pack_token,
    next_date_for_weekday,
};

use super::auth_routes::ScopedDb;
use super::{infer_base_url, AppState};

fn broadcast_social(st: &AppState, event_type: &str, room_id: Option<String>, payload: serde_json::Value) {
    let _ = st.social_tx.send(crate::models::SocialRealtimeEvent {
        event_type: event_type.to_string(),
        room_id,
        payload,
        timestamp: Utc::now().to_rfc3339(),
    });
}

// -----------------------------------------------------------------------------
// Analytics, Network LAN Info & Backup Restore
// -----------------------------------------------------------------------------

pub async fn get_analytics(ScopedDb(db): ScopedDb) -> AppResult<Json<AcademicAnalytics>> {
    Ok(Json(db.get_academic_analytics()?))
}

pub async fn import_backup(
    ScopedDb(db): ScopedDb,
    Json(payload): Json<FullBackupPayload>,
) -> AppResult<Json<BackupRestoreSummary>> {
    Ok(Json(db.restore_full_backup(payload)?))
}

pub async fn get_network_info(headers: HeaderMap) -> Json<NetworkInfo> {
    let base_url = infer_base_url(&headers);
    let lan_ip = detect_local_lan_ip();
    let port = base_url
        .rsplit(':')
        .next()
        .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
        .unwrap_or(8080);

    let lan_url = lan_ip.as_ref().map(|ip| format!("http://{ip}:{port}"));
    let lan_qr_svg = lan_url
        .as_deref()
        .and_then(render_qr_svg)
        .or_else(|| render_qr_svg(&base_url));

    Json(NetworkInfo {
        lan_ip,
        base_url,
        lan_url,
        lan_qr_svg,
    })
}

// -----------------------------------------------------------------------------
// Social Overview, Profile & Portable Share Card
// -----------------------------------------------------------------------------

pub async fn get_social_overview(ScopedDb(db): ScopedDb) -> AppResult<Json<SocialOverview>> {
    Ok(Json(db.get_social_overview()?))
}

pub async fn get_profile(ScopedDb(db): ScopedDb) -> AppResult<Json<StudentProfile>> {
    Ok(Json(db.get_profile()?))
}

pub async fn update_profile(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Json(req): Json<UpdateProfileRequest>,
) -> AppResult<Json<StudentProfile>> {
    let prof = db.update_profile(req)?;
    broadcast_social(&st, "profile_updated", None, json!(prof));
    Ok(Json(prof))
}

pub async fn get_share_card(
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
) -> AppResult<Json<ShareCardResponse>> {
    let payload = db.build_my_share_payload()?;
    let token = encode_friend_share_token(&payload)?;
    let base = infer_base_url(&headers);
    let lan_base = if base.contains("localhost") || base.contains("127.0.0.1") {
        if let Some(ip) = detect_local_lan_ip() {
            let port = base
                .rsplit(':')
                .next()
                .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
                .unwrap_or(8080);
            format!("http://{ip}:{port}")
        } else {
            base
        }
    } else {
        base
    };

    let share_url = format!(
        "{}/#amigos?import={}",
        lan_base.trim_end_matches('/'),
        urlencoding::encode(&token)
    );
    let qr_target = if share_url.len() <= 1600 {
        share_url.as_str()
    } else {
        token.as_str()
    };
    let qr_svg = render_qr_svg(qr_target).or_else(|| render_qr_svg(&payload.friend_code));

    Ok(Json(ShareCardResponse {
        token,
        share_url,
        qr_svg,
        payload,
    }))
}

// -----------------------------------------------------------------------------
// Friends CRUD, Live User Connection, Token/Image/Text Schedule Import & Nudges
// -----------------------------------------------------------------------------

pub async fn list_friends(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<Friend>>> {
    Ok(Json(db.list_friends()?))
}

pub async fn create_friend(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateFriendRequest>,
) -> AppResult<(StatusCode, Json<Friend>)> {
    let f = db.create_friend(req)?;
    Ok((StatusCode::CREATED, Json(f)))
}

pub async fn connect_user_friend(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Json(req): Json<ConnectUserFriendRequest>,
) -> AppResult<(StatusCode, Json<Friend>)> {
    let f = db.connect_registered_user_as_friend(&req.user_id_or_username)?;
    broadcast_social(&st, "friend_connected", None, json!({ "friend_name": f.name }));
    Ok((StatusCode::CREATED, Json(f)))
}

pub async fn update_friend(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateFriendRequest>,
) -> AppResult<Json<Friend>> {
    Ok(Json(db.update_friend(&id, req)?))
}

pub async fn delete_friend(ScopedDb(db): ScopedDb, Path(id): Path<String>) -> AppResult<StatusCode> {
    db.delete_friend(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn import_friend_token(
    ScopedDb(db): ScopedDb,
    Json(req): Json<ImportFriendTokenRequest>,
) -> AppResult<(StatusCode, Json<Friend>)> {
    let payload = decode_friend_share_token(&req.token)?;
    let friend = db.upsert_friend_from_share(payload)?;
    Ok((StatusCode::CREATED, Json(friend)))
}

#[derive(Deserialize)]
pub struct FriendScheduleTextBody {
    pub text: String,
    pub replace_existing: Option<bool>,
}

pub async fn import_friend_schedule_text(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(body): Json<FriendScheduleTextBody>,
) -> AppResult<Json<Friend>> {
    if body.text.trim().is_empty() {
        return Err(AppError::BadRequest("El texto del horario está vacío".into()));
    }
    let parsed = parse_raw_schedule_text(&body.text);
    if parsed.blocks.is_empty() {
        return Err(AppError::BadRequest(
            "No se detectaron bloques horarios válidos en el texto".into(),
        ));
    }
    let blocks: Vec<CreateFriendBlockRequest> = parsed
        .blocks
        .into_iter()
        .map(|b| CreateFriendBlockRequest {
            title: b.title,
            course_code: Some(b.course_code),
            day_of_week: b.day_of_week,
            start_time: b.start_time,
            end_time: b.end_time,
            room: Some(b.room),
            color: Some(b.color),
        })
        .collect();
    let updated = db.add_friend_blocks(&id, body.replace_existing.unwrap_or(false), blocks)?;
    Ok(Json(updated))
}

pub async fn import_friend_schedule_upload(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    mut multipart: Multipart,
) -> AppResult<Json<Friend>> {
    let mut filename = String::from("horario.png");
    let mut content_type = String::from("application/octet-stream");
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut replace_existing = true;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Error leyendo archivo: {e}")))?
    {
        if field.name() == Some("replace_existing") {
            if let Ok(t) = field.text().await {
                replace_existing = t != "false" && t != "0";
            }
            continue;
        }
        if field.name() == Some("file") || file_bytes.is_none() {
            if let Some(n) = field.file_name() {
                filename = n.to_string();
            }
            if let Some(ct) = field.content_type() {
                content_type = ct.to_string();
            }
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Error leyendo archivo: {e}")))?;
            if !bytes.is_empty() {
                file_bytes = Some(bytes.to_vec());
            }
        }
    }

    let bytes = file_bytes.ok_or_else(|| AppError::BadRequest("No se adjuntó ningún archivo".into()))?;
    let parsed = tokio::task::spawn_blocking(move || {
        parse_uploaded_schedule(&filename, &content_type, &bytes)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Error interpretando horario del amigo: {e}")))??;

    if parsed.blocks.is_empty() {
        return Err(AppError::BadRequest(
            "No se detectaron bloques horarios claros en la imagen o archivo.".into(),
        ));
    }

    let blocks: Vec<CreateFriendBlockRequest> = parsed
        .blocks
        .into_iter()
        .map(|b| CreateFriendBlockRequest {
            title: b.title,
            course_code: Some(b.course_code),
            day_of_week: b.day_of_week,
            start_time: b.start_time,
            end_time: b.end_time,
            room: Some(b.room),
            color: Some(b.color),
        })
        .collect();
    let updated = db.add_friend_blocks(&id, replace_existing, blocks)?;
    Ok(Json(updated))
}

#[derive(Deserialize)]
pub struct NudgeBody {
    pub message: Option<String>,
}

pub async fn nudge_friend(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(body): Json<NudgeBody>,
) -> AppResult<Json<serde_json::Value>> {
    let friend = db.get_friend(&id)?;
    let profile = db.get_profile()?;
    let msg = body
        .message
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("¡Vamos con toda en este bloque, {}! 💪", friend.name));

    let dedup = format!("nudge:{}:{}", friend.id, Uuid::new_v4());
    let now_hhmm = Utc::now().format("%H:%M").to_string();
    if let Some(notif) = db.insert_notification_if_new(
        &dedup,
        "system",
        &format!("Ánimo enviado a {}", friend.name),
        &msg,
        &now_hhmm,
        0,
        Some(&friend.id),
    )? {
        let _ = st.notif_tx.send(notif);
    }

    broadcast_social(
        &st,
        "nudge",
        None,
        json!({
            "from": profile.name,
            "to_id": friend.id,
            "to_name": friend.name,
            "message": msg,
        }),
    );

    Ok(Json(json!({
        "ok": true,
        "friend_name": friend.name,
        "message": msg,
    })))
}

// -----------------------------------------------------------------------------
// Friend Circles ("Grupos de Amigos")
// -----------------------------------------------------------------------------

pub async fn list_friend_circles(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<FriendCircle>>> {
    Ok(Json(db.list_friend_circles()?))
}

pub async fn create_friend_circle(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateFriendCircleRequest>,
) -> AppResult<(StatusCode, Json<FriendCircle>)> {
    Ok((StatusCode::CREATED, Json(db.create_friend_circle(req)?)))
}

pub async fn update_friend_circle(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateFriendCircleRequest>,
) -> AppResult<Json<FriendCircle>> {
    Ok(Json(db.update_friend_circle(&id, req)?))
}

pub async fn delete_friend_circle(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_friend_circle(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// -----------------------------------------------------------------------------
// Friend Schedule Assignments ("Asignaciones con Amigos": Socializar / Trabajo)
// -----------------------------------------------------------------------------

pub async fn list_friend_assignments(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<Vec<FriendAssignment>>> {
    Ok(Json(db.list_friend_assignments()?))
}

pub async fn create_friend_assignment(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    Json(req): Json<CreateFriendAssignmentRequest>,
) -> AppResult<(StatusCode, Json<FriendAssignmentResponse>)> {
    let (assignment, ev, participant_names) = db.create_friend_assignment(req)?;
    let prefs = db.get_notification_prefs()?;
    let base_url = infer_base_url(&headers);
    let links = build_event_sync_links(
        &base_url,
        &prefs.calendar_feed_token,
        Some(&ev.id),
        &ev.title,
        &ev.event_date,
        &ev.start_time,
        &ev.end_time,
        &ev.location,
        &ev.description,
        &prefs.timezone,
    );
    let (whatsapp_text, whatsapp_url) = build_whatsapp_invite(
        &ev.title,
        &ev.event_date,
        &ev.start_time,
        &ev.end_time,
        &ev.location,
        &participant_names,
    );

    broadcast_social(
        &st,
        "assignment_created",
        None,
        json!({
            "id": assignment.id,
            "title": assignment.title,
            "purpose": assignment.purpose,
            "creator_name": assignment.creator_name,
        }),
    );

    Ok((
        StatusCode::CREATED,
        Json(FriendAssignmentResponse {
            assignment,
            calendar_links: links,
            whatsapp_text,
            whatsapp_url,
        }),
    ))
}

pub async fn respond_friend_assignment(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<RespondAssignmentRequest>,
) -> AppResult<Json<FriendAssignment>> {
    let updated = db.respond_friend_assignment(&id, req)?;
    broadcast_social(&st, "assignment_updated", None, json!(updated));
    Ok(Json(updated))
}

pub async fn delete_friend_assignment(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_friend_assignment(&id)?;
    broadcast_social(&st, "assignment_deleted", None, json!({ "id": id }));
    Ok(StatusCode::NO_CONTENT)
}

// -----------------------------------------------------------------------------
// Schedule Matcher & Meetup Scheduler
// -----------------------------------------------------------------------------

pub async fn match_schedules(
    ScopedDb(db): ScopedDb,
    Json(req): Json<SocialMatchRequest>,
) -> AppResult<Json<SocialMatchResponse>> {
    let res = db.match_schedules_with_friends(
        &req.friend_ids,
        req.min_minutes.unwrap_or(45),
        req.include_sunday.unwrap_or(false),
    )?;
    Ok(Json(res))
}

pub async fn schedule_meetup(
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    Json(req): Json<ScheduleMeetupRequest>,
) -> AppResult<(StatusCode, Json<MeetupResponse>)> {
    if req.title.trim().is_empty() {
        return Err(AppError::BadRequest("El título de la quedada es obligatorio".into()));
    }
    let prefs = db.get_notification_prefs()?;
    let tz: Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
    let today = Utc::now().with_timezone(&tz).date_naive();

    let event_date = req
        .event_date
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| {
            let wd = req.day_of_week.unwrap_or(1).clamp(1, 7);
            next_date_for_weekday(today, wd).format("%Y-%m-%d").to_string()
        });

    let all_friends = db.list_friends()?;
    let participant_names: Vec<String> = all_friends
        .into_iter()
        .filter(|f| req.friend_ids.iter().any(|id| id == &f.id))
        .map(|f| f.name)
        .collect();

    let loc = req.location.unwrap_or_else(|| "Campus universitario".into());
    let mut desc = if participant_names.is_empty() {
        "Sesión coordinada en Ateneo.".to_string()
    } else {
        format!("Con amigos: {}.", participant_names.join(", "))
    };
    if let Some(ref extra) = req.notes {
        if !extra.trim().is_empty() {
            desc.push_str(&format!("\n{}", extra.trim()));
        }
    }

    let ev = db.create_event(CreateEventRequest {
        semester_id: None,
        course_id: None,
        title: req.title.trim().to_string(),
        course_name: Some("Con amigos".into()),
        category: Some(req.category.unwrap_or_else(|| "reunion".into())),
        event_date: event_date.clone(),
        start_time: req.start_time.clone(),
        end_time: req.end_time.clone(),
        location: Some(loc.clone()),
        description: Some(desc.clone()),
        priority: Some("media".into()),
        recurrence_rule: None,
        reminder_minutes: Some(vec![60, 15]),
        weight_percent: None,
        source: Some("social".into()),
        original_transcript: None,
        audio_url: None,
        color: Some("#2D6A4F".into()),
    })?;

    let base_url = infer_base_url(&headers);
    let links = build_event_sync_links(
        &base_url,
        &prefs.calendar_feed_token,
        Some(&ev.id),
        &ev.title,
        &ev.event_date,
        &ev.start_time,
        &ev.end_time,
        &ev.location,
        &ev.description,
        &prefs.timezone,
    );
    let (whatsapp_text, whatsapp_url) = build_whatsapp_invite(
        &ev.title,
        &ev.event_date,
        &ev.start_time,
        &ev.end_time,
        &ev.location,
        &participant_names,
    );

    Ok((
        StatusCode::CREATED,
        Json(MeetupResponse {
            event: ev,
            calendar_links: links,
            whatsapp_text,
            whatsapp_url,
        }),
    ))
}

// -----------------------------------------------------------------------------
// Study Groups & Deliverables
// -----------------------------------------------------------------------------

pub async fn list_study_groups(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<StudyGroup>>> {
    Ok(Json(db.list_study_groups()?))
}

pub async fn create_study_group(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateStudyGroupRequest>,
) -> AppResult<(StatusCode, Json<StudyGroup>)> {
    Ok((StatusCode::CREATED, Json(db.create_study_group(req)?)))
}

pub async fn delete_study_group(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_study_group(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_group_deliverable(
    ScopedDb(db): ScopedDb,
    Path(group_id): Path<String>,
    Json(req): Json<CreateDeliverableRequest>,
) -> AppResult<(StatusCode, Json<GroupDeliverable>)> {
    Ok((
        StatusCode::CREATED,
        Json(db.create_group_deliverable(&group_id, req)?),
    ))
}

pub async fn update_group_deliverable(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateDeliverableRequest>,
) -> AppResult<Json<GroupDeliverable>> {
    Ok(Json(db.update_group_deliverable(&id, req)?))
}

pub async fn delete_group_deliverable(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_group_deliverable(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// -----------------------------------------------------------------------------
// Live Study Rooms (Synchronized Pomodoro + Chat + Goals + SSE)
// -----------------------------------------------------------------------------

pub async fn list_study_rooms(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<StudyRoom>>> {
    Ok(Json(db.list_study_rooms()?))
}

pub async fn get_study_room(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<Json<StudyRoom>> {
    Ok(Json(db.get_study_room(&id)?))
}

pub async fn create_study_room(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateStudyRoomRequest>,
) -> AppResult<(StatusCode, Json<StudyRoom>)> {
    let room = db.create_study_room(req)?;
    broadcast_social(&st, "room_updated", Some(room.id.clone()), json!(room));
    Ok((StatusCode::CREATED, Json(room)))
}

pub async fn delete_study_room(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_study_room(&id)?;
    broadcast_social(&st, "room_deleted", Some(id), json!({}));
    Ok(StatusCode::NO_CONTENT)
}

pub async fn join_study_room(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<RoomJoinRequest>,
) -> AppResult<Json<StudyRoom>> {
    let room = db.join_study_room(&id, req)?;
    broadcast_social(&st, "room_updated", Some(room.id.clone()), json!(room));
    Ok(Json(room))
}

pub async fn control_room_timer(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<RoomTimerActionRequest>,
) -> AppResult<Json<StudyRoom>> {
    let room = db.control_room_timer(
        &id,
        &req.action,
        req.duration_minutes,
        req.actor_name.as_deref(),
    )?;
    broadcast_social(&st, "timer", Some(room.id.clone()), json!(room));
    Ok(Json(room))
}

pub async fn post_room_message(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<PostRoomMessageRequest>,
) -> AppResult<(StatusCode, Json<RoomMessage>)> {
    let msg = db.post_room_message(&id, req)?;
    let etype = if msg.kind == "reaction" { "reaction" } else { "message" };
    broadcast_social(&st, etype, Some(msg.room_id.clone()), json!(msg));
    Ok((StatusCode::CREATED, Json(msg)))
}

pub async fn add_room_goal(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<AddRoomGoalRequest>,
) -> AppResult<(StatusCode, Json<RoomGoal>)> {
    let goal = db.add_room_goal(&id, req)?;
    if let Ok(room) = db.get_study_room(&goal.room_id) {
        broadcast_social(&st, "room_updated", Some(room.id.clone()), json!(room));
    }
    Ok((StatusCode::CREATED, Json(goal)))
}

pub async fn toggle_room_goal(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<ToggleRoomGoalRequest>,
) -> AppResult<Json<RoomGoal>> {
    let goal = db.toggle_room_goal(&id, req.done)?;
    if req.done {
        let _ = db.record_academic_activity(crate::models::RecordActivityRequest {
            action: "room_study".into(),
            minutes: Some(15),
            double_reward: Some(false),
        });
    }
    if let Ok(room) = db.get_study_room(&goal.room_id) {
        broadcast_social(&st, "room_updated", Some(room.id.clone()), json!(room));
    }
    Ok(Json(goal))
}

pub async fn social_sse(
    State(st): State<AppState>,
) -> Sse<impl futures_core::Stream<Item = Result<SseEvent, Infallible>>> {
    let rx = st.social_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(item) => {
            let data = serde_json::to_string(&item).unwrap_or_default();
            Some(Ok(SseEvent::default().event("social").data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    )
}

// -----------------------------------------------------------------------------
// Study Packs (Share Notes + Flashcards)
// -----------------------------------------------------------------------------

pub async fn export_study_pack(
    ScopedDb(db): ScopedDb,
    Json(req): Json<ExportStudyPackRequest>,
) -> AppResult<Json<ExportStudyPackResponse>> {
    let payload = db.build_study_pack(
        req.title,
        req.course_name,
        req.note_ids,
        req.flashcard_ids,
    )?;
    if payload.notes.is_empty() && payload.flashcards.is_empty() {
        return Err(AppError::BadRequest(
            "No hay apuntes ni tarjetas seleccionadas para empaquetar".into(),
        ));
    }
    let token = encode_study_pack_token(&payload)?;
    let qr_svg = if token.len() <= 1600 {
        render_qr_svg(&token)
    } else {
        None
    };
    Ok(Json(ExportStudyPackResponse {
        token,
        payload,
        qr_svg,
    }))
}

pub async fn import_study_pack(
    ScopedDb(db): ScopedDb,
    Json(req): Json<ImportStudyPackRequest>,
) -> AppResult<(StatusCode, Json<ImportStudyPackResult>)> {
    let pack = decode_study_pack_token(&req.token)?;
    let title = pack.title.clone();
    let author_name = pack.author_name.clone();
    let (notes_imported, flashcards_imported) = db.import_study_pack(pack)?;
    Ok((
        StatusCode::CREATED,
        Json(ImportStudyPackResult {
            title,
            author_name,
            notes_imported,
            flashcards_imported,
        }),
    ))
}
