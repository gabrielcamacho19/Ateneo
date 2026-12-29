use serde::{Deserialize, Serialize};

pub const SUBJECT_PALETTE: &[&str] = &[
    "#1E4D6B", // Oxford Cobalt
    "#2D6A4F", // Botanical Sage
    "#C84B31", // Warm Terracotta
    "#9A6B2F", // Ochre Bronze
    "#3B5B78", // Slate Harbor
    "#7A3B5E", // Academic Plum
    "#2C6E73", // Deep Teal
    "#5B6E2D", // Olive Ink
    "#8A4B2A", // Sienna
    "#3D4A6B", // Steel Indigo
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Semester {
    pub id: String,
    pub name: String,
    pub start_date: String, // YYYY-MM-DD
    pub end_date: String,   // YYYY-MM-DD
    pub timezone: String,   // e.g. "America/Bogota"
    pub grade_scale_max: f64,
    pub passing_grade: f64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSemesterRequest {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub timezone: Option<String>,
    pub grade_scale_max: Option<f64>,
    pub passing_grade: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub id: String,
    pub semester_id: String,
    pub code: String,
    pub name: String,
    pub professor: String,
    pub room: String,
    pub credits: f64,
    pub color: String,
    pub absences: i32,
    pub max_absences: i32,
    pub target_grade: f64,
    pub notes_summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCourseRequest {
    pub semester_id: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub professor: Option<String>,
    pub room: Option<String>,
    pub credits: Option<f64>,
    pub color: Option<String>,
    pub max_absences: Option<i32>,
    pub target_grade: Option<f64>,
    pub notes_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCourseRequest {
    pub code: Option<String>,
    pub name: Option<String>,
    pub professor: Option<String>,
    pub room: Option<String>,
    pub credits: Option<f64>,
    pub color: Option<String>,
    pub absences: Option<i32>,
    pub max_absences: Option<i32>,
    pub target_grade: Option<f64>,
    pub notes_summary: Option<String>,
}

/// A recurring weekly class slot (Mon=1 .. Sun=7)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleBlock {
    pub id: String,
    pub semester_id: String,
    pub course_id: Option<String>,
    pub title: String,
    pub course_code: String,
    pub day_of_week: u8, // 1=Lunes .. 7=Domingo
    pub start_time: String, // "HH:MM" 24h
    pub end_time: String,   // "HH:MM" 24h
    pub room: String,
    pub professor: String,
    pub block_type: String, // "clase" | "laboratorio" | "tutoria" | "monitoria" | "seminario"
    pub color: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateScheduleBlockRequest {
    pub semester_id: Option<String>,
    pub course_id: Option<String>,
    pub title: String,
    pub course_code: Option<String>,
    pub day_of_week: u8,
    pub start_time: String,
    pub end_time: String,
    pub room: Option<String>,
    pub professor: Option<String>,
    pub block_type: Option<String>,
    pub color: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkImportScheduleRequest {
    pub semester_id: Option<String>,
    pub replace_existing: Option<bool>,
    pub blocks: Vec<CreateScheduleBlockRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedScheduleCandidate {
    pub title: String,
    pub course_code: String,
    pub day_of_week: u8,
    pub day_name: String,
    pub start_time: String,
    pub end_time: String,
    pub room: String,
    pub professor: String,
    pub block_type: String,
    pub color: String,
    pub confidence: f32,
    pub source_snippet: String,
    pub conflict_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleParseResponse {
    pub source_format: String,
    pub raw_text_preview: String,
    pub blocks: Vec<ParsedScheduleCandidate>,
    pub warnings: Vec<String>,
    pub detected_days: Vec<String>,
    pub stats: ScheduleParseStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleParseStats {
    pub total_blocks: usize,
    pub unique_subjects: usize,
    pub total_weekly_hours: f64,
    pub avg_confidence: f32,
    pub conflict_count: usize,
}

/// Dated academic event (exam, quiz, deadline, presentation, study meeting, voice-created event)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicEvent {
    pub id: String,
    pub semester_id: String,
    pub course_id: Option<String>,
    pub title: String,
    pub course_name: String,
    pub category: String, // "parcial" | "quiz" | "entrega" | "sustentacion" | "tutoria" | "reunion" | "clase" | "otro"
    pub event_date: String, // YYYY-MM-DD
    pub start_time: String, // HH:MM
    pub end_time: String,   // HH:MM
    pub location: String,
    pub description: String,
    pub priority: String, // "alta" | "media" | "baja"
    pub recurrence_rule: Option<String>, // e.g., "FREQ=WEEKLY;BYDAY=TU"
    pub reminder_minutes: Vec<i32>,      // e.g., [1440, 120, 30]
    pub weight_percent: Option<f64>,
    pub source: String, // "manual" | "voice" | "task" | "import"
    pub original_transcript: Option<String>,
    pub audio_url: Option<String>,
    pub completed: bool,
    pub color: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEventRequest {
    pub semester_id: Option<String>,
    pub course_id: Option<String>,
    pub title: String,
    pub course_name: Option<String>,
    pub category: Option<String>,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub location: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub recurrence_rule: Option<String>,
    pub reminder_minutes: Option<Vec<i32>>,
    pub weight_percent: Option<f64>,
    pub source: Option<String>,
    pub original_transcript: Option<String>,
    pub audio_url: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateEventRequest {
    pub title: Option<String>,
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub category: Option<String>,
    pub event_date: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub recurrence_rule: Option<String>,
    pub reminder_minutes: Option<Vec<i32>>,
    pub weight_percent: Option<f64>,
    pub completed: Option<bool>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticChip {
    pub kind: String,  // "day" | "time" | "category" | "subject" | "location" | "weight" | "recurrence" | "reminder"
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictInfo {
    pub conflict_type: String, // "schedule_block" | "event"
    pub title: String,
    pub start_time: String,
    pub end_time: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceParseRequest {
    pub transcript: String,
    pub reference_date: Option<String>, // YYYY-MM-DD override for testing or client TZ
    pub timezone: Option<String>,
    pub audio_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceParseResult {
    pub transcript: String,
    pub title: String,
    pub category: String,
    pub course_id: Option<String>,
    pub course_name: String,
    pub event_date: String,
    pub day_label: String,
    pub start_time: String,
    pub end_time: String,
    pub location: String,
    pub priority: String,
    pub recurrence_rule: Option<String>,
    pub reminder_minutes: Vec<i32>,
    pub weight_percent: Option<f64>,
    pub color: String,
    pub confidence: f32,
    pub chips: Vec<SemanticChip>,
    pub conflicts: Vec<ConflictInfo>,
    pub warnings: Vec<String>,
    pub calendar_links: CalendarSyncLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarSyncLinks {
    pub ics_download_url: String,
    pub google_calendar_url: String,
    pub outlook_calendar_url: String,
    pub webcal_url: String,
    pub qr_svg: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceCapture {
    pub id: String,
    pub transcript: String,
    pub audio_filename: Option<String>,
    pub audio_url: Option<String>,
    pub duration_secs: Option<f64>,
    pub event_id: Option<String>,
    pub parsed_summary: String,
    pub confidence: f32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeItem {
    pub id: String,
    pub course_id: String,
    pub name: String,
    pub weight_percent: f64, // 0..100
    pub score: Option<f64>,  // None means not graded yet
    pub max_score: f64,      // default 5.0
    pub due_date: Option<String>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGradeItemRequest {
    pub course_id: String,
    pub name: String,
    pub weight_percent: f64,
    pub score: Option<f64>,
    pub max_score: Option<f64>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGradeItemRequest {
    pub name: Option<String>,
    pub weight_percent: Option<f64>,
    pub score: Option<Option<f64>>,
    pub max_score: Option<f64>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseGradeSummary {
    pub course: Course,
    pub items: Vec<GradeItem>,
    pub graded_weight_percent: f64,
    pub remaining_weight_percent: f64,
    pub current_weighted_points: f64,
    pub current_average_on_graded: Option<f64>,
    pub needed_to_pass: Option<f64>,
    pub needed_for_target: Option<f64>,
    pub pass_status: String, // "aprobado_seguro" | "alcanzable" | "exigente" | "imposible" | "sin_notas"
    pub absence_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicOverviewGrades {
    pub scale_max: f64,
    pub passing_grade: f64,
    pub total_credits: f64,
    pub semester_gpa: Option<f64>,
    pub projected_gpa: Option<f64>,
    pub courses: Vec<CourseGradeSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicTask {
    pub id: String,
    pub semester_id: String,
    pub course_id: Option<String>,
    pub course_name: String,
    pub title: String,
    pub description: String,
    pub status: String,   // "todo" | "in_progress" | "done"
    pub priority: String, // "alta" | "media" | "baja"
    pub due_date: Option<String>, // YYYY-MM-DD
    pub due_time: Option<String>, // HH:MM
    pub estimated_minutes: i32,
    pub checklist: Vec<ChecklistItem>,
    pub color: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub semester_id: Option<String>,
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub due_time: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub checklist: Option<Vec<ChecklistItem>>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTaskRequest {
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub due_time: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub checklist: Option<Vec<ChecklistItem>>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudySession {
    pub id: String,
    pub course_id: Option<String>,
    pub course_name: String,
    pub mode: String, // "pomodoro" | "deep_work" | "custom"
    pub duration_minutes: i32,
    pub notes: String,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStudySessionRequest {
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub mode: Option<String>,
    pub duration_minutes: i32,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyNote {
    pub id: String,
    pub course_id: Option<String>,
    pub course_name: String,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertNoteRequest {
    pub id: Option<String>,
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub title: String,
    pub content: String,
    pub tags: Option<Vec<String>>,
    pub pinned: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flashcard {
    pub id: String,
    pub course_id: Option<String>,
    pub course_name: String,
    pub front: String,
    pub back: String,
    pub repetitions: i32,
    pub ease_factor: f64,
    pub interval_days: i32,
    pub next_review: String, // YYYY-MM-DD
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFlashcardRequest {
    pub course_id: Option<String>,
    pub course_name: Option<String>,
    pub front: String,
    pub back: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewFlashcardRequest {
    pub quality: u8, // 0..5 (SM-2)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationPreferences {
    pub enabled: bool,
    pub sound_enabled: bool,
    pub class_lead_minutes: Vec<i32>,
    pub exam_lead_minutes: Vec<i32>,
    pub task_lead_minutes: Vec<i32>,
    pub quiet_hours_start: Option<String>, // "22:30"
    pub quiet_hours_end: Option<String>,   // "06:30"
    pub timezone: String,
    pub calendar_feed_token: String,
    pub stt_provider: String, // "browser" | "openai_whisper"
    pub whisper_api_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateNotificationPrefsRequest {
    pub enabled: Option<bool>,
    pub sound_enabled: Option<bool>,
    pub class_lead_minutes: Option<Vec<i32>>,
    pub exam_lead_minutes: Option<Vec<i32>>,
    pub task_lead_minutes: Option<Vec<i32>>,
    pub quiet_hours_start: Option<String>,
    pub quiet_hours_end: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub kind: String, // "class" | "exam" | "task" | "system"
    pub title: String,
    pub body: String,
    pub scheduled_for: String,
    pub lead_minutes: i32,
    pub reference_id: Option<String>,
    pub read: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub semester: Semester,
    pub server_now_iso: String,
    pub local_date: String,
    pub local_time: String,
    pub local_weekday: u8,
    pub local_weekday_name: String,
    pub current_class: Option<ScheduleBlock>,
    pub next_class: Option<NextClassInfo>,
    pub today_classes: Vec<ScheduleBlock>,
    pub today_events: Vec<AcademicEvent>,
    pub upcoming_events: Vec<AcademicEvent>,
    pub pending_tasks_count: usize,
    pub urgent_tasks: Vec<AcademicTask>,
    pub due_flashcards_count: usize,
    pub weekly_study_minutes: i32,
    pub study_minutes_by_course: Vec<CourseStudyStat>,
    pub semester_gpa: Option<f64>,
    pub total_credits: f64,
    pub weekly_class_hours: f64,
    pub unread_notifications: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextClassInfo {
    pub block: ScheduleBlock,
    pub starts_in_minutes: i64,
    pub is_today: bool,
    pub day_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseStudyStat {
    pub course_name: String,
    pub minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullBackupPayload {
    pub exported_at: String,
    pub version: String,
    pub semesters: Vec<Semester>,
    pub courses: Vec<Course>,
    pub schedule_blocks: Vec<ScheduleBlock>,
    pub events: Vec<AcademicEvent>,
    pub grade_items: Vec<GradeItem>,
    pub tasks: Vec<AcademicTask>,
    pub study_sessions: Vec<StudySession>,
    pub notes: Vec<StudyNote>,
    pub flashcards: Vec<Flashcard>,
}

pub fn weekday_name_es(day: u8) -> &'static str {
    match day {
        1 => "Lunes",
        2 => "Martes",
        3 => "Miércoles",
        4 => "Jueves",
        5 => "Viernes",
        6 => "Sábado",
        7 => "Domingo",
        _ => "Lunes",
    }
}

pub fn weekday_short_es(day: u8) -> &'static str {
    match day {
        1 => "Lun",
        2 => "Mar",
        3 => "Mié",
        4 => "Jue",
        5 => "Vie",
        6 => "Sáb",
        7 => "Dom",
        _ => "Lun",
    }
}

pub fn weekday_ical_byday(day: u8) -> &'static str {
    match day {
        1 => "MO",
        2 => "TU",
        3 => "WE",
        4 => "TH",
        5 => "FR",
        6 => "SA",
        7 => "SU",
        _ => "MO",
    }
}

pub fn parse_hhmm_to_minutes(hhmm: &str) -> Option<i32> {
    let parts: Vec<&str> = hhmm.trim().split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let h: i32 = parts[0].parse().ok()?;
    let m: i32 = parts[1].parse().ok()?;
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

pub fn pick_course_color(seed: &str) -> String {
    let mut hash: usize = 5381;
    for b in seed.to_lowercase().bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(b as usize);
    }
    SUBJECT_PALETTE[hash % SUBJECT_PALETTE.len()].to_string()
}
