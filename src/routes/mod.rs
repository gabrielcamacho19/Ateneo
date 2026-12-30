mod auth_routes;
mod catalog_routes;
mod gamification_routes;
mod social_routes;

use std::convert::Infallible;
use std::path::PathBuf;
use std::time::Duration;

use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode, Uri},
    response::{
        sse::{Event as SseEvent, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, patch, post},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use chrono_tz::Tz;
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    services::ServeDir,
    trace::TraceLayer,
};
use uuid::Uuid;

use crate::calendar::{
    build_event_sync_links, generate_adhoc_event_ics, generate_event_ics,
    generate_full_calendar_ics, render_qr_svg,
};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    BulkImportScheduleRequest, ClearScheduleResponse, CreateCourseRequest, CreateEventRequest,
    CreateFlashcardRequest, CreateGradeItemRequest, CreateScheduleBlockRequest,
    CreateSemesterRequest, CreateStudySessionRequest, CreateTaskRequest, DuplicateSemesterRequest,
    NotificationItem, RecordActivityRequest, ReviewFlashcardRequest, SemesterSummary,
    SocialRealtimeEvent, UpdateCourseRequest, UpdateEventRequest, UpdateGradeItemRequest,
    UpdateNotificationPrefsRequest, UpdateTaskRequest, UpsertNoteRequest, VoiceParseRequest,
};
use crate::nlp::{parse_spanish_voice_event, NlpContext};
use crate::schedule_parser::image_ocr::windows_native_ocr_available;
use crate::schedule_parser::{parse_raw_schedule_text, parse_uploaded_schedule};
use auth_routes::ScopedDb;

#[derive(RustEmbed)]
#[folder = "static/"]
struct EmbeddedStatic;

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub notif_tx: broadcast::Sender<NotificationItem>,
    pub social_tx: broadcast::Sender<SocialRealtimeEvent>,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
}

async fn serve_embedded_static(State(st): State<AppState>, uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let rel = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    // Optional dev override if ATENEO_STATIC_DIR explicitly points to a directory on disk
    if !st.static_dir.as_os_str().is_empty() && st.static_dir.join(rel).is_file() {
        if let Ok(bytes) = std::fs::read(st.static_dir.join(rel)) {
            let mime = mime_guess::from_path(rel).first_or_octet_stream();
            return (
                StatusCode::OK,
                [(header::CONTENT_TYPE, mime.as_ref().to_string())],
                bytes,
            )
                .into_response();
        }
    }

    if let Some(asset) = EmbeddedStatic::get(rel) {
        let mime = mime_guess::from_path(rel).first_or_octet_stream();
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, mime.as_ref().to_string())],
            asset.data.into_owned(),
        )
            .into_response();
    }

    // SPA fallback to embedded index.html
    if let Some(index) = EmbeddedStatic::get("index.html") {
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string())],
            index.data.into_owned(),
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "Recurso no encontrado").into_response()
}

pub fn build_router(state: AppState) -> Router {
    let audio_dir = state.data_dir.join("uploads").join("audio");
    let _ = std::fs::create_dir_all(&audio_dir);

    let api = Router::new()
        .route("/health", get(health_check))
        // Authentication & Public Schedule Share
        .route("/auth/me", get(auth_routes::auth_me))
        .route("/auth/register", post(auth_routes::auth_register))
        .route("/auth/login", post(auth_routes::auth_login))
        .route("/auth/logout", post(auth_routes::auth_logout))
        .route("/auth/change-password", post(auth_routes::auth_change_password))
        .route("/auth/users/search", get(auth_routes::search_users))
        .route("/public/schedule/{code}", get(auth_routes::get_public_schedule))
        .route("/dashboard", get(get_dashboard))
        .route("/analytics", get(social_routes::get_analytics))
        .route("/network/info", get(social_routes::get_network_info))
        .route("/demo/seed", post(seed_demo))
        .route("/backup/export", get(export_backup))
        .route(
            "/backup/import",
            post(social_routes::import_backup).layer(DefaultBodyLimit::max(25 * 1024 * 1024)),
        )
        // Semesters (full CRUD + summary + duplicate + per-semester schedule)
        .route("/semesters", get(list_semesters).post(create_semester))
        .route("/semesters/summary", get(list_semester_summaries))
        .route("/semesters/{id}", delete(delete_semester))
        .route("/semesters/{id}/activate", post(activate_semester))
        .route("/semesters/{id}/duplicate", post(duplicate_semester))
        .route("/semesters/{id}/schedule", get(list_semester_schedule))
        // Courses
        .route("/courses", get(list_courses).post(create_course))
        .route("/courses/{id}", patch(update_course).delete(delete_course))
        // Schedule & Smart Importer
        .route(
            "/schedule",
            get(list_schedule)
                .post(create_schedule_block)
                .delete(clear_schedule),
        )
        .route(
            "/schedule/{id}",
            axum::routing::put(update_schedule_block).delete(delete_schedule_block),
        )
        .route(
            "/schedule/parse-upload",
            post(parse_schedule_upload).layer(DefaultBodyLimit::max(25 * 1024 * 1024)),
        )
        .route("/schedule/parse-text", post(parse_schedule_text_route))
        .route("/schedule/import", post(import_schedule_bulk))
        // Voice & Events
        .route("/voice/parse", post(parse_voice_event))
        .route(
            "/voice/upload-audio",
            post(upload_voice_audio).layer(DefaultBodyLimit::max(25 * 1024 * 1024)),
        )
        .route("/voice/captures", get(list_voice_captures))
        .route("/events", get(list_events).post(create_event))
        .route("/events/{id}", patch(update_event).delete(delete_event))
        .route("/events/{id}/links", get(get_event_sync_links))
        // Native Calendar Sync (.ics, webcal, QR)
        .route("/calendar/schedule.ics", get(download_schedule_ics))
        .route("/calendar/event/{id_ics}", get(download_event_ics))
        .route("/calendar/adhoc.ics", get(download_adhoc_ics))
        .route("/calendar/feed/{token_ics}", get(subscribe_calendar_feed))
        .route("/calendar/sync-info", get(get_calendar_sync_info))
        // Grades & GPA
        .route("/grades/overview", get(get_grades_overview))
        .route("/grades", post(create_grade_item))
        .route("/grades/{id}", patch(update_grade_item).delete(delete_grade_item))
        // Tasks
        .route("/tasks", get(list_tasks).post(create_task))
        .route("/tasks/{id}", patch(update_task).delete(delete_task))
        // Study Workspace
        .route("/study/sessions", get(list_study_sessions).post(create_study_session))
        .route("/notes", get(list_notes).post(upsert_note))
        .route("/notes/{id}", delete(delete_note))
        .route("/flashcards", get(list_flashcards).post(create_flashcard))
        .route("/flashcards/{id}/review", post(review_flashcard))
        .route("/flashcards/{id}", delete(delete_flashcard))
        // Notifications & SSE
        .route("/notifications", get(list_notifications))
        .route("/notifications/read", post(mark_notifications_read))
        .route("/notifications/test", post(send_test_notification))
        .route(
            "/notifications/prefs",
            get(get_notification_prefs).patch(update_notification_prefs),
        )
        .route("/notifications/stream", get(notifications_sse))
        // University Course Catalog (Pontificia Universidad Javeriana)
        .route("/catalog", get(catalog_routes::search_catalog))
        .route("/catalog/meta", get(catalog_routes::get_catalog_meta))
        .route("/catalog/enroll", post(catalog_routes::enroll_catalog_course))
        .route("/catalog/enroll-batch", post(catalog_routes::enroll_catalog_batch))
        // Social: Profile, Friends, Schedule Matching, Meetups, Groups, Live Study Rooms & Packs
        .route("/social/overview", get(social_routes::get_social_overview))
        .route(
            "/social/profile",
            get(social_routes::get_profile).patch(social_routes::update_profile),
        )
        .route("/social/share-card", get(social_routes::get_share_card))
        .route(
            "/social/friends",
            get(social_routes::list_friends).post(social_routes::create_friend),
        )
        .route(
            "/social/friends/import-token",
            post(social_routes::import_friend_token),
        )
        .route(
            "/social/friends/connect-user",
            post(social_routes::connect_user_friend),
        )
        .route(
            "/social/friends/{id}",
            patch(social_routes::update_friend).delete(social_routes::delete_friend),
        )
        .route(
            "/social/friends/{id}/import-schedule-text",
            post(social_routes::import_friend_schedule_text),
        )
        .route(
            "/social/friends/{id}/import-schedule-upload",
            post(social_routes::import_friend_schedule_upload)
                .layer(DefaultBodyLimit::max(25 * 1024 * 1024)),
        )
        .route("/social/friends/{id}/nudge", post(social_routes::nudge_friend))
        .route(
            "/social/circles",
            get(social_routes::list_friend_circles).post(social_routes::create_friend_circle),
        )
        .route(
            "/social/circles/{id}",
            patch(social_routes::update_friend_circle).delete(social_routes::delete_friend_circle),
        )
        .route(
            "/social/assignments",
            get(social_routes::list_friend_assignments).post(social_routes::create_friend_assignment),
        )
        .route(
            "/social/assignments/{id}/respond",
            patch(social_routes::respond_friend_assignment),
        )
        .route(
            "/social/assignments/{id}",
            delete(social_routes::delete_friend_assignment),
        )
        .route("/social/match", post(social_routes::match_schedules))
        .route("/social/meetup", post(social_routes::schedule_meetup))
        .route(
            "/social/groups",
            get(social_routes::list_study_groups).post(social_routes::create_study_group),
        )
        .route("/social/groups/{id}", delete(social_routes::delete_study_group))
        .route(
            "/social/groups/{id}/deliverables",
            post(social_routes::create_group_deliverable),
        )
        .route(
            "/social/deliverables/{id}",
            patch(social_routes::update_group_deliverable)
                .delete(social_routes::delete_group_deliverable),
        )
        .route(
            "/social/rooms",
            get(social_routes::list_study_rooms).post(social_routes::create_study_room),
        )
        .route(
            "/social/rooms/{id}",
            get(social_routes::get_study_room).delete(social_routes::delete_study_room),
        )
        .route("/social/rooms/{id}/join", post(social_routes::join_study_room))
        .route("/social/rooms/{id}/timer", post(social_routes::control_room_timer))
        .route(
            "/social/rooms/{id}/messages",
            post(social_routes::post_room_message),
        )
        .route("/social/rooms/{id}/goals", post(social_routes::add_room_goal))
        .route("/social/goals/{id}", patch(social_routes::toggle_room_goal))
        .route("/social/stream", get(social_routes::social_sse))
        .route("/social/packs/export", post(social_routes::export_study_pack))
        .route("/social/packs/import", post(social_routes::import_study_pack))
        // Gamification: Streaks, Coins, Quests, Shop, Lofi Pet, Achievements, Arcade & Wrapped
        .route("/gamification/overview", get(gamification_routes::get_overview))
        .route("/gamification/checkin", post(gamification_routes::daily_checkin))
        .route("/gamification/quests/{id}/claim", post(gamification_routes::claim_quest))
        .route("/gamification/shop/buy", post(gamification_routes::buy_shop_item))
        .route("/gamification/equip", post(gamification_routes::equip_item))
        .route("/gamification/streak-freeze", post(gamification_routes::streak_freeze))
        .route("/gamification/minigames/finish", post(gamification_routes::finish_minigame))
        .route("/gamification/activity", post(gamification_routes::record_activity))
        .route(
            "/gamification/squad-challenge/claim",
            post(gamification_routes::claim_squad_challenge),
        )
        .route("/gamification/wrapped", get(gamification_routes::get_weekly_wrapped));

    Router::new()
        .nest("/api", api)
        .nest_service("/uploads/audio", ServeDir::new(audio_dir))
        .fallback(serve_embedded_static)
        .with_state(state)
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

// -----------------------------------------------------------------------------
// Helpers
// -----------------------------------------------------------------------------

pub(super) fn infer_base_url(headers: &HeaderMap) -> String {
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:8080");
    format!("{proto}://{host}")
}

fn ics_response(filename: &str, body: String, inline: bool) -> Response {
    let disp = if inline {
        format!("inline; filename=\"{filename}\"")
    } else {
        format!("attachment; filename=\"{filename}\"")
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, disp),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        body,
    )
        .into_response()
}

// -----------------------------------------------------------------------------
// Handlers
// -----------------------------------------------------------------------------

async fn health_check() -> Json<serde_json::Value> {
    let ocr_tesseract = std::process::Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let ocr_windows = windows_native_ocr_available();
    let ocr_engine = if ocr_tesseract {
        "tesseract_local"
    } else if ocr_windows {
        "windows_native_ocr_local"
    } else {
        "none"
    };
    let pdf_available = std::process::Command::new("pdftotext")
        .arg("-v")
        .output()
        .is_ok();

    Json(json!({
        "status": "ok",
        "service": "ateneo",
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": {
            "ocr_tesseract": ocr_tesseract,
            "ocr_windows_native": ocr_windows,
            "ocr_available": ocr_tesseract || ocr_windows,
            "ocr_engine": ocr_engine,
            "ocr_uses_ai_tokens": false,
            "pdf_poppler": pdf_available,
            "spreadsheet_excel_csv": true,
            "icalendar_rfc5545": true,
            "spanish_nlp": true,
            "sse_notifications": true,
            "social_friends_rooms": true,
            "academic_analytics": true,
            "backup_restore": true,
            "puj_course_catalog": true,
            "local_accounts_auth": true
        }
    }))
}

async fn get_dashboard(ScopedDb(db): ScopedDb) -> AppResult<Json<crate::models::DashboardSnapshot>> {
    Ok(Json(db.get_dashboard_snapshot()?))
}

async fn seed_demo(ScopedDb(db): ScopedDb) -> AppResult<Json<serde_json::Value>> {
    db.seed_demo_semester()?;
    Ok(Json(json!({ "ok": true })))
}

async fn export_backup(ScopedDb(db): ScopedDb) -> AppResult<Response> {
    let payload = db.export_full_backup()?;
    let json_str = serde_json::to_string_pretty(&payload)
        .map_err(|e| AppError::Internal(format!("Error serializando respaldo: {e}")))?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"ateneo-respaldo.json\"".to_string(),
            ),
        ],
        json_str,
    )
        .into_response())
}

// Semesters
async fn list_semesters(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::Semester>>> {
    Ok(Json(db.list_semesters()?))
}

async fn list_semester_summaries(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<SemesterSummary>>> {
    Ok(Json(db.list_semester_summaries()?))
}

async fn create_semester(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateSemesterRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Semester>)> {
    Ok((StatusCode::CREATED, Json(db.create_semester(req)?)))
}

async fn activate_semester(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<Json<crate::models::Semester>> {
    Ok(Json(db.activate_semester(&id)?))
}

async fn delete_semester(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<Json<crate::models::Semester>> {
    Ok(Json(db.delete_semester(&id)?))
}

async fn duplicate_semester(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<DuplicateSemesterRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Semester>)> {
    Ok((StatusCode::CREATED, Json(db.duplicate_semester(&id, req)?)))
}

async fn list_semester_schedule(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<crate::models::ScheduleBlock>>> {
    Ok(Json(db.list_schedule_blocks(Some(&id))?))
}

// Courses
async fn list_courses(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::Course>>> {
    Ok(Json(db.list_courses(None)?))
}

async fn create_course(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateCourseRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Course>)> {
    Ok((StatusCode::CREATED, Json(db.create_course(req)?)))
}

async fn update_course(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateCourseRequest>,
) -> AppResult<Json<crate::models::Course>> {
    Ok(Json(db.update_course(&id, req)?))
}

async fn delete_course(ScopedDb(db): ScopedDb, Path(id): Path<String>) -> AppResult<StatusCode> {
    db.delete_course(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Schedule Blocks
async fn list_schedule(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::ScheduleBlock>>> {
    Ok(Json(db.list_schedule_blocks(None)?))
}

async fn create_schedule_block(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateScheduleBlockRequest>,
) -> AppResult<(StatusCode, Json<crate::models::ScheduleBlock>)> {
    Ok((StatusCode::CREATED, Json(db.create_schedule_block(req)?)))
}

async fn update_schedule_block(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<CreateScheduleBlockRequest>,
) -> AppResult<Json<crate::models::ScheduleBlock>> {
    Ok(Json(db.update_schedule_block(&id, req)?))
}

async fn delete_schedule_block(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_schedule_block(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ClearScheduleQuery {
    semester_id: Option<String>,
    include_courses: Option<bool>,
}

async fn clear_schedule(
    ScopedDb(db): ScopedDb,
    Query(q): Query<ClearScheduleQuery>,
) -> AppResult<Json<ClearScheduleResponse>> {
    Ok(Json(db.clear_semester_schedule(
        q.semester_id.as_deref(),
        q.include_courses.unwrap_or(false),
    )?))
}

#[derive(Deserialize)]
struct ParseTextBody {
    text: String,
}

async fn parse_schedule_text_route(
    Json(body): Json<ParseTextBody>,
) -> AppResult<Json<crate::models::ScheduleParseResponse>> {
    if body.text.trim().is_empty() {
        return Err(AppError::BadRequest("El texto del horario está vacío".into()));
    }
    Ok(Json(parse_raw_schedule_text(&body.text)))
}

async fn parse_schedule_upload(
    mut multipart: Multipart,
) -> AppResult<Json<crate::models::ScheduleParseResponse>> {
    let mut filename = String::from("horario.txt");
    let mut content_type = String::from("application/octet-stream");
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Error leyendo archivo multipart: {e}")))?
    {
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
                .map_err(|e| AppError::BadRequest(format!("Error leyendo contenido: {e}")))?;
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
    .map_err(|e| AppError::Internal(format!("Error en tarea de análisis: {e}")))??;

    Ok(Json(parsed))
}

async fn import_schedule_bulk(
    ScopedDb(db): ScopedDb,
    Json(req): Json<BulkImportScheduleRequest>,
) -> AppResult<Json<Vec<crate::models::ScheduleBlock>>> {
    Ok(Json(db.bulk_import_schedule(req)?))
}

// Voice & Events
async fn parse_voice_event(
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    Json(req): Json<VoiceParseRequest>,
) -> AppResult<Json<crate::models::VoiceParseResult>> {
    if req.transcript.trim().is_empty() {
        return Err(AppError::BadRequest("La transcripción de voz está vacía".into()));
    }
    let prefs = db.get_notification_prefs()?;
    let tz_str = req.timezone.unwrap_or_else(|| prefs.timezone.clone());
    let tz: Tz = tz_str.parse().unwrap_or(chrono_tz::America::Bogota);
    let reference_date = req
        .reference_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Utc::now().with_timezone(&tz).date_naive());

    let courses = db.list_courses(None)?;
    let ctx = NlpContext {
        reference_date,
        courses: &courses,
    };

    let placeholder_links = crate::models::CalendarSyncLinks {
        ics_download_url: String::new(),
        google_calendar_url: String::new(),
        outlook_calendar_url: String::new(),
        webcal_url: String::new(),
        qr_svg: None,
    };
    let mut parsed = parse_spanish_voice_event(&req.transcript, &ctx, vec![], placeholder_links);
    parsed.conflicts = db
        .detect_conflicts(&parsed.event_date, &parsed.start_time, &parsed.end_time)?;

    let base_url = infer_base_url(&headers);
    let desc = format!("Creado por voz: \"{}\"", parsed.transcript);
    parsed.calendar_links = build_event_sync_links(
        &base_url,
        &prefs.calendar_feed_token,
        None,
        &parsed.title,
        &parsed.event_date,
        &parsed.start_time,
        &parsed.end_time,
        &parsed.location,
        &desc,
        &tz_str,
    );

    Ok(Json(parsed))
}

#[derive(Serialize)]
struct AudioUploadResponse {
    audio_filename: String,
    audio_url: String,
    size_bytes: usize,
    transcript: Option<String>,
    parsed: Option<crate::models::VoiceParseResult>,
    stt_note: String,
}

async fn upload_voice_audio(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> AppResult<Json<AudioUploadResponse>> {
    let mut orig_name = String::from("nota_voz.webm");
    let mut audio_bytes: Option<Vec<u8>> = None;
    let mut transcript: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Error leyendo audio multipart: {e}")))?
    {
        match field.name() {
            Some("transcript") => {
                if let Ok(t) = field.text().await {
                    if !t.trim().is_empty() {
                        transcript = Some(t.trim().to_string());
                    }
                }
            }
            _ => {
                if let Some(n) = field.file_name() {
                    orig_name = n.to_string();
                }
                if let Ok(b) = field.bytes().await {
                    if !b.is_empty() {
                        audio_bytes = Some(b.to_vec());
                    }
                }
            }
        }
    }

    let bytes = audio_bytes.ok_or_else(|| AppError::BadRequest("No se recibió archivo de audio".into()))?;
    let ext = orig_name
        .rsplit('.')
        .next()
        .filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("webm")
        .to_lowercase();

    let saved_name = format!("{}.{ext}", Uuid::new_v4());
    let dest = st.data_dir.join("uploads").join("audio").join(&saved_name);
    std::fs::write(&dest, &bytes)
        .map_err(|e| AppError::Internal(format!("No se pudo guardar archivo de audio: {e}")))?;

    let audio_url = format!("/uploads/audio/{saved_name}");
    let mut parsed = None;

    if let Some(ref tr) = transcript {
        let prefs = db.get_notification_prefs()?;
        let tz: Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let courses = db.list_courses(None)?;
        let ctx = NlpContext {
            reference_date: Utc::now().with_timezone(&tz).date_naive(),
            courses: &courses,
        };
        let placeholder = crate::models::CalendarSyncLinks {
            ics_download_url: String::new(),
            google_calendar_url: String::new(),
            outlook_calendar_url: String::new(),
            webcal_url: String::new(),
            qr_svg: None,
        };
        let mut p = parse_spanish_voice_event(tr, &ctx, vec![], placeholder);
        p.conflicts = db.detect_conflicts(&p.event_date, &p.start_time, &p.end_time)?;
        let base_url = infer_base_url(&headers);
        p.calendar_links = build_event_sync_links(
            &base_url,
            &prefs.calendar_feed_token,
            None,
            &p.title,
            &p.event_date,
            &p.start_time,
            &p.end_time,
            &p.location,
            tr,
            &prefs.timezone,
        );
        parsed = Some(p);
    }

    let stt_note = if transcript.is_some() {
        "Audio archivado y transcrito en vivo correctamente.".into()
    } else {
        "Audio guardado correctamente. Escribe o dicta la transcripción para interpretarla y agendarla automáticamente.".into()
    };

    Ok(Json(AudioUploadResponse {
        audio_filename: saved_name,
        audio_url,
        size_bytes: bytes.len(),
        transcript,
        parsed,
        stt_note,
    }))
}

async fn list_voice_captures(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<Vec<crate::models::VoiceCapture>>> {
    Ok(Json(db.list_voice_captures()?))
}

async fn list_events(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::AcademicEvent>>> {
    Ok(Json(db.list_events(None)?))
}

async fn create_event(
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    Json(req): Json<CreateEventRequest>,
) -> AppResult<(StatusCode, Json<serde_json::Value>)> {
    let transcript = req.original_transcript.clone();
    let audio_url = req.audio_url.clone();
    let source = req.source.clone().unwrap_or_else(|| "manual".into());
    let ev = db.create_event(req)?;

    if source == "voice" {
        if let Some(ref tr) = transcript {
            let summary = format!(
                "{} · {} · {}–{}",
                ev.title, ev.event_date, ev.start_time, ev.end_time
            );
            let _ = db.record_voice_capture(
                tr,
                None,
                audio_url,
                None,
                Some(ev.id.clone()),
                &summary,
                0.95,
            );
        }
    }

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

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "event": ev,
            "calendar_links": links
        })),
    ))
}

async fn update_event(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateEventRequest>,
) -> AppResult<Json<crate::models::AcademicEvent>> {
    Ok(Json(db.update_event(&id, req)?))
}

async fn delete_event(ScopedDb(db): ScopedDb, Path(id): Path<String>) -> AppResult<StatusCode> {
    db.delete_event(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_event_sync_links(
    ScopedDb(db): ScopedDb,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<crate::models::CalendarSyncLinks>> {
    let ev = db.get_event(&id)?;
    let prefs = db.get_notification_prefs()?;
    let base_url = infer_base_url(&headers);
    Ok(Json(build_event_sync_links(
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
    )))
}

// Native Calendar Feeds (.ics / webcal / QR)
async fn download_schedule_ics(ScopedDb(db): ScopedDb) -> AppResult<Response> {
    let sem = db.get_active_semester()?;
    let prefs = db.get_notification_prefs()?;
    let blocks = db.list_schedule_blocks(Some(&sem.id))?;
    let events = db.list_events(Some(&sem.id))?;
    let tasks = db.list_tasks(Some(&sem.id))?;
    let ics = generate_full_calendar_ics(&sem, &blocks, &events, &tasks, &prefs.timezone);
    Ok(ics_response("ateneo-horario-completo.ics", ics, false))
}

async fn download_event_ics(
    ScopedDb(db): ScopedDb,
    Path(id_ics): Path<String>,
) -> AppResult<Response> {
    let id = id_ics.strip_suffix(".ics").unwrap_or(&id_ics);
    let ev = db.get_event(id)?;
    let prefs = db.get_notification_prefs()?;
    let ics = generate_event_ics(&ev, &prefs.timezone);
    let fname = format!("ateneo-evento-{id}.ics");
    Ok(ics_response(&fname, ics, false))
}

#[derive(Deserialize)]
struct AdhocIcsQuery {
    title: String,
    date: String,
    start: String,
    end: String,
    location: Option<String>,
    description: Option<String>,
    tz: Option<String>,
}

async fn download_adhoc_ics(Query(q): Query<AdhocIcsQuery>) -> Response {
    let ics = generate_adhoc_event_ics(
        &q.title,
        &q.date,
        &q.start,
        &q.end,
        q.location.as_deref().unwrap_or(""),
        q.description.as_deref().unwrap_or(""),
        q.tz.as_deref().unwrap_or("America/Bogota"),
        &[1440, 120, 30],
    );
    ics_response("ateneo-evento.ics", ics, false)
}

async fn subscribe_calendar_feed(
    State(st): State<AppState>,
    Path(token_ics): Path<String>,
) -> AppResult<Response> {
    let token = token_ics.strip_suffix(".ics").unwrap_or(&token_ics);
    let prefs = st.db.get_notification_prefs()?;
    if token != prefs.calendar_feed_token {
        return Err(AppError::NotFound("Token de calendario inválido".into()));
    }
    let sem = st.db.get_active_semester()?;
    let blocks = st.db.list_schedule_blocks(Some(&sem.id))?;
    let events = st.db.list_events(Some(&sem.id))?;
    let tasks = st.db.list_tasks(Some(&sem.id))?;
    let ics = generate_full_calendar_ics(&sem, &blocks, &events, &tasks, &prefs.timezone);
    Ok(ics_response("ateneo-feed.ics", ics, true))
}

async fn get_calendar_sync_info(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<serde_json::Value>> {
    let prefs = st.db.get_notification_prefs()?;
    let base_url = infer_base_url(&headers);
    let clean_base = base_url.trim_end_matches('/');
    let host = clean_base
        .strip_prefix("https://")
        .or_else(|| clean_base.strip_prefix("http://"))
        .unwrap_or(clean_base);

    let https_feed_url = format!("{clean_base}/api/calendar/feed/{}.ics", prefs.calendar_feed_token);
    let webcal_url = format!("webcal://{host}/api/calendar/feed/{}.ics", prefs.calendar_feed_token);
    let schedule_download_url = format!("{clean_base}/api/calendar/schedule.ics");
    let google_subscribe_url = format!(
        "https://calendar.google.com/calendar/r?cid={}",
        urlencoding::encode(&webcal_url)
    );
    let qr_svg = render_qr_svg(&https_feed_url);

    Ok(Json(json!({
        "timezone": prefs.timezone,
        "https_feed_url": https_feed_url,
        "webcal_url": webcal_url,
        "schedule_download_url": schedule_download_url,
        "google_subscribe_url": google_subscribe_url,
        "qr_svg": qr_svg,
    })))
}

// Grades
async fn get_grades_overview(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<crate::models::AcademicOverviewGrades>> {
    Ok(Json(db.get_academic_grades_overview()?))
}

async fn create_grade_item(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateGradeItemRequest>,
) -> AppResult<(StatusCode, Json<crate::models::GradeItem>)> {
    Ok((StatusCode::CREATED, Json(db.create_grade_item(req)?)))
}

async fn update_grade_item(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateGradeItemRequest>,
) -> AppResult<Json<crate::models::GradeItem>> {
    Ok(Json(db.update_grade_item(&id, req)?))
}

async fn delete_grade_item(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_grade_item(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Tasks
async fn list_tasks(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::AcademicTask>>> {
    Ok(Json(db.list_tasks(None)?))
}

async fn create_task(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateTaskRequest>,
) -> AppResult<(StatusCode, Json<crate::models::AcademicTask>)> {
    Ok((StatusCode::CREATED, Json(db.create_task(req)?)))
}

async fn update_task(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<UpdateTaskRequest>,
) -> AppResult<Json<crate::models::AcademicTask>> {
    let was_done = db
        .list_tasks(None)
        .ok()
        .and_then(|list| list.into_iter().find(|t| t.id == id))
        .map(|t| t.status == "done")
        .unwrap_or(false);
    let updated = db.update_task(&id, req)?;
    if !was_done && updated.status == "done" {
        let _ = db.record_academic_activity(RecordActivityRequest {
            action: "task".into(),
            minutes: None,
            double_reward: Some(false),
        });
    }
    Ok(Json(updated))
}

async fn delete_task(ScopedDb(db): ScopedDb, Path(id): Path<String>) -> AppResult<StatusCode> {
    db.delete_task(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Study sessions, Notes & Flashcards
async fn list_study_sessions(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<Vec<crate::models::StudySession>>> {
    Ok(Json(db.list_study_sessions()?))
}

async fn create_study_session(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateStudySessionRequest>,
) -> AppResult<(StatusCode, Json<crate::models::StudySession>)> {
    let mins = req.duration_minutes;
    let sess = db.create_study_session(req)?;
    let _ = db.record_academic_activity(RecordActivityRequest {
        action: "pomodoro".into(),
        minutes: Some(mins),
        double_reward: Some(false),
    });
    Ok((StatusCode::CREATED, Json(sess)))
}

async fn list_notes(ScopedDb(db): ScopedDb) -> AppResult<Json<Vec<crate::models::StudyNote>>> {
    Ok(Json(db.list_notes()?))
}

async fn upsert_note(
    ScopedDb(db): ScopedDb,
    Json(req): Json<UpsertNoteRequest>,
) -> AppResult<Json<crate::models::StudyNote>> {
    Ok(Json(db.upsert_note(req)?))
}

async fn delete_note(ScopedDb(db): ScopedDb, Path(id): Path<String>) -> AppResult<StatusCode> {
    db.delete_note(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_flashcards(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<Vec<crate::models::Flashcard>>> {
    Ok(Json(db.list_flashcards()?))
}

async fn create_flashcard(
    ScopedDb(db): ScopedDb,
    Json(req): Json<CreateFlashcardRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Flashcard>)> {
    Ok((StatusCode::CREATED, Json(db.create_flashcard(req)?)))
}

async fn review_flashcard(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
    Json(req): Json<ReviewFlashcardRequest>,
) -> AppResult<Json<crate::models::Flashcard>> {
    let card = db.review_flashcard(&id, req.quality)?;
    let _ = db.record_academic_activity(RecordActivityRequest {
        action: "flashcard".into(),
        minutes: None,
        double_reward: Some(false),
    });
    Ok(Json(card))
}

async fn delete_flashcard(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    db.delete_flashcard(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Notifications & SSE
async fn list_notifications(
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<Vec<NotificationItem>>> {
    Ok(Json(db.list_notifications()?))
}

#[derive(Deserialize)]
struct MarkReadBody {
    id: Option<String>,
}

async fn mark_notifications_read(
    ScopedDb(db): ScopedDb,
    Json(body): Json<MarkReadBody>,
) -> AppResult<Json<serde_json::Value>> {
    db.mark_notifications_read(body.id.as_deref())?;
    Ok(Json(json!({ "ok": true })))
}

async fn send_test_notification(
    State(st): State<AppState>,
    ScopedDb(db): ScopedDb,
) -> AppResult<Json<NotificationItem>> {
    let dedup = format!("test:{}", Uuid::new_v4());
    let now = Utc::now().format("%H:%M").to_string();
    let item = db
        .insert_notification_if_new(
            &dedup,
            "system",
            "Recordatorio de prueba activo",
            "Tus notificaciones en tiempo real para clases, parciales y entregas están funcionando.",
            &now,
            0,
            None,
        )?
        .ok_or_else(|| AppError::Internal("No se pudo crear notificación de prueba".into()))?;
    let _ = st.notif_tx.send(item.clone());
    Ok(Json(item))
}

async fn get_notification_prefs(
    State(st): State<AppState>,
) -> AppResult<Json<crate::models::NotificationPreferences>> {
    Ok(Json(st.db.get_notification_prefs()?))
}

async fn update_notification_prefs(
    State(st): State<AppState>,
    Json(req): Json<UpdateNotificationPrefsRequest>,
) -> AppResult<Json<crate::models::NotificationPreferences>> {
    Ok(Json(st.db.update_notification_prefs(req)?))
}

async fn notifications_sse(
    State(st): State<AppState>,
) -> Sse<impl futures_core::Stream<Item = Result<SseEvent, Infallible>>> {
    let rx = st.notif_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(item) => {
            let data = serde_json::to_string(&item).unwrap_or_default();
            Some(Ok(SseEvent::default().event("notification").data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    )
}
