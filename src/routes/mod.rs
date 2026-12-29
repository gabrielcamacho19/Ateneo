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
    BulkImportScheduleRequest, CreateCourseRequest, CreateEventRequest, CreateFlashcardRequest,
    CreateGradeItemRequest, CreateScheduleBlockRequest, CreateSemesterRequest,
    CreateStudySessionRequest, CreateTaskRequest, NotificationItem, ReviewFlashcardRequest,
    UpdateCourseRequest, UpdateEventRequest, UpdateGradeItemRequest,
    UpdateNotificationPrefsRequest, UpdateTaskRequest, UpsertNoteRequest, VoiceParseRequest,
};
use crate::nlp::{parse_spanish_voice_event, NlpContext};
use crate::schedule_parser::{parse_raw_schedule_text, parse_uploaded_schedule};

#[derive(RustEmbed)]
#[folder = "static/"]
struct EmbeddedStatic;

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub notif_tx: broadcast::Sender<NotificationItem>,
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
        .route("/dashboard", get(get_dashboard))
        .route("/demo/seed", post(seed_demo))
        .route("/backup/export", get(export_backup))
        // Semesters
        .route("/semesters", get(list_semesters).post(create_semester))
        .route("/semesters/{id}/activate", post(activate_semester))
        // Courses
        .route("/courses", get(list_courses).post(create_course))
        .route("/courses/{id}", patch(update_course).delete(delete_course))
        // Schedule & Smart Importer
        .route("/schedule", get(list_schedule).post(create_schedule_block))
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
        .route("/notifications/stream", get(notifications_sse));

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

fn infer_base_url(headers: &HeaderMap) -> String {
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
    let ocr_available = std::process::Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let pdf_available = std::process::Command::new("pdftotext")
        .arg("-v")
        .output()
        .is_ok();

    Json(json!({
        "status": "ok",
        "service": "ateneo",
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": {
            "ocr_tesseract": ocr_available,
            "pdf_poppler": pdf_available,
            "spreadsheet_excel_csv": true,
            "icalendar_rfc5545": true,
            "spanish_nlp": true,
            "sse_notifications": true
        }
    }))
}

async fn get_dashboard(State(st): State<AppState>) -> AppResult<Json<crate::models::DashboardSnapshot>> {
    Ok(Json(st.db.get_dashboard_snapshot()?))
}

async fn seed_demo(State(st): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    st.db.seed_demo_semester()?;
    Ok(Json(json!({ "ok": true })))
}

async fn export_backup(State(st): State<AppState>) -> AppResult<Response> {
    let payload = st.db.export_full_backup()?;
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
async fn list_semesters(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::Semester>>> {
    Ok(Json(st.db.list_semesters()?))
}

async fn create_semester(
    State(st): State<AppState>,
    Json(req): Json<CreateSemesterRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Semester>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_semester(req)?)))
}

async fn activate_semester(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<crate::models::Semester>> {
    Ok(Json(st.db.activate_semester(&id)?))
}

// Courses
async fn list_courses(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::Course>>> {
    Ok(Json(st.db.list_courses(None)?))
}

async fn create_course(
    State(st): State<AppState>,
    Json(req): Json<CreateCourseRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Course>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_course(req)?)))
}

async fn update_course(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateCourseRequest>,
) -> AppResult<Json<crate::models::Course>> {
    Ok(Json(st.db.update_course(&id, req)?))
}

async fn delete_course(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<StatusCode> {
    st.db.delete_course(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Schedule Blocks
async fn list_schedule(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::ScheduleBlock>>> {
    Ok(Json(st.db.list_schedule_blocks(None)?))
}

async fn create_schedule_block(
    State(st): State<AppState>,
    Json(req): Json<CreateScheduleBlockRequest>,
) -> AppResult<(StatusCode, Json<crate::models::ScheduleBlock>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_schedule_block(req)?)))
}

async fn update_schedule_block(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<CreateScheduleBlockRequest>,
) -> AppResult<Json<crate::models::ScheduleBlock>> {
    Ok(Json(st.db.update_schedule_block(&id, req)?))
}

async fn delete_schedule_block(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    st.db.delete_schedule_block(&id)?;
    Ok(StatusCode::NO_CONTENT)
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
    State(st): State<AppState>,
    Json(req): Json<BulkImportScheduleRequest>,
) -> AppResult<Json<Vec<crate::models::ScheduleBlock>>> {
    Ok(Json(st.db.bulk_import_schedule(req)?))
}

// Voice & Events
async fn parse_voice_event(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VoiceParseRequest>,
) -> AppResult<Json<crate::models::VoiceParseResult>> {
    if req.transcript.trim().is_empty() {
        return Err(AppError::BadRequest("La transcripción de voz está vacía".into()));
    }
    let prefs = st.db.get_notification_prefs()?;
    let tz_str = req.timezone.unwrap_or_else(|| prefs.timezone.clone());
    let tz: Tz = tz_str.parse().unwrap_or(chrono_tz::America::Bogota);
    let reference_date = req
        .reference_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Utc::now().with_timezone(&tz).date_naive());

    let courses = st.db.list_courses(None)?;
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
    parsed.conflicts = st
        .db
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
        let prefs = st.db.get_notification_prefs()?;
        let tz: Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let courses = st.db.list_courses(None)?;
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
        p.conflicts = st.db.detect_conflicts(&p.event_date, &p.start_time, &p.end_time)?;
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
    State(st): State<AppState>,
) -> AppResult<Json<Vec<crate::models::VoiceCapture>>> {
    Ok(Json(st.db.list_voice_captures()?))
}

async fn list_events(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::AcademicEvent>>> {
    Ok(Json(st.db.list_events(None)?))
}

async fn create_event(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateEventRequest>,
) -> AppResult<(StatusCode, Json<serde_json::Value>)> {
    let transcript = req.original_transcript.clone();
    let audio_url = req.audio_url.clone();
    let source = req.source.clone().unwrap_or_else(|| "manual".into());
    let ev = st.db.create_event(req)?;

    if source == "voice" {
        if let Some(ref tr) = transcript {
            let summary = format!(
                "{} · {} · {}–{}",
                ev.title, ev.event_date, ev.start_time, ev.end_time
            );
            let _ = st.db.record_voice_capture(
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

    let prefs = st.db.get_notification_prefs()?;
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
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateEventRequest>,
) -> AppResult<Json<crate::models::AcademicEvent>> {
    Ok(Json(st.db.update_event(&id, req)?))
}

async fn delete_event(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<StatusCode> {
    st.db.delete_event(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_event_sync_links(
    State(st): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<crate::models::CalendarSyncLinks>> {
    let ev = st.db.get_event(&id)?;
    let prefs = st.db.get_notification_prefs()?;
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
async fn download_schedule_ics(State(st): State<AppState>) -> AppResult<Response> {
    let sem = st.db.get_active_semester()?;
    let prefs = st.db.get_notification_prefs()?;
    let blocks = st.db.list_schedule_blocks(Some(&sem.id))?;
    let events = st.db.list_events(Some(&sem.id))?;
    let tasks = st.db.list_tasks(Some(&sem.id))?;
    let ics = generate_full_calendar_ics(&sem, &blocks, &events, &tasks, &prefs.timezone);
    Ok(ics_response("ateneo-horario-completo.ics", ics, false))
}

async fn download_event_ics(
    State(st): State<AppState>,
    Path(id_ics): Path<String>,
) -> AppResult<Response> {
    let id = id_ics.strip_suffix(".ics").unwrap_or(&id_ics);
    let ev = st.db.get_event(id)?;
    let prefs = st.db.get_notification_prefs()?;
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
    State(st): State<AppState>,
) -> AppResult<Json<crate::models::AcademicOverviewGrades>> {
    Ok(Json(st.db.get_academic_grades_overview()?))
}

async fn create_grade_item(
    State(st): State<AppState>,
    Json(req): Json<CreateGradeItemRequest>,
) -> AppResult<(StatusCode, Json<crate::models::GradeItem>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_grade_item(req)?)))
}

async fn update_grade_item(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateGradeItemRequest>,
) -> AppResult<Json<crate::models::GradeItem>> {
    Ok(Json(st.db.update_grade_item(&id, req)?))
}

async fn delete_grade_item(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    st.db.delete_grade_item(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Tasks
async fn list_tasks(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::AcademicTask>>> {
    Ok(Json(st.db.list_tasks(None)?))
}

async fn create_task(
    State(st): State<AppState>,
    Json(req): Json<CreateTaskRequest>,
) -> AppResult<(StatusCode, Json<crate::models::AcademicTask>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_task(req)?)))
}

async fn update_task(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<UpdateTaskRequest>,
) -> AppResult<Json<crate::models::AcademicTask>> {
    Ok(Json(st.db.update_task(&id, req)?))
}

async fn delete_task(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<StatusCode> {
    st.db.delete_task(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Study sessions, Notes & Flashcards
async fn list_study_sessions(
    State(st): State<AppState>,
) -> AppResult<Json<Vec<crate::models::StudySession>>> {
    Ok(Json(st.db.list_study_sessions()?))
}

async fn create_study_session(
    State(st): State<AppState>,
    Json(req): Json<CreateStudySessionRequest>,
) -> AppResult<(StatusCode, Json<crate::models::StudySession>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_study_session(req)?)))
}

async fn list_notes(State(st): State<AppState>) -> AppResult<Json<Vec<crate::models::StudyNote>>> {
    Ok(Json(st.db.list_notes()?))
}

async fn upsert_note(
    State(st): State<AppState>,
    Json(req): Json<UpsertNoteRequest>,
) -> AppResult<Json<crate::models::StudyNote>> {
    Ok(Json(st.db.upsert_note(req)?))
}

async fn delete_note(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<StatusCode> {
    st.db.delete_note(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_flashcards(
    State(st): State<AppState>,
) -> AppResult<Json<Vec<crate::models::Flashcard>>> {
    Ok(Json(st.db.list_flashcards()?))
}

async fn create_flashcard(
    State(st): State<AppState>,
    Json(req): Json<CreateFlashcardRequest>,
) -> AppResult<(StatusCode, Json<crate::models::Flashcard>)> {
    Ok((StatusCode::CREATED, Json(st.db.create_flashcard(req)?)))
}

async fn review_flashcard(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<ReviewFlashcardRequest>,
) -> AppResult<Json<crate::models::Flashcard>> {
    Ok(Json(st.db.review_flashcard(&id, req.quality)?))
}

async fn delete_flashcard(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    st.db.delete_flashcard(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

// Notifications & SSE
async fn list_notifications(
    State(st): State<AppState>,
) -> AppResult<Json<Vec<NotificationItem>>> {
    Ok(Json(st.db.list_notifications()?))
}

#[derive(Deserialize)]
struct MarkReadBody {
    id: Option<String>,
}

async fn mark_notifications_read(
    State(st): State<AppState>,
    Json(body): Json<MarkReadBody>,
) -> AppResult<Json<serde_json::Value>> {
    st.db.mark_notifications_read(body.id.as_deref())?;
    Ok(Json(json!({ "ok": true })))
}

async fn send_test_notification(
    State(st): State<AppState>,
) -> AppResult<Json<NotificationItem>> {
    let dedup = format!("test:{}", Uuid::new_v4());
    let now = Utc::now().format("%H:%M").to_string();
    let item = st
        .db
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
