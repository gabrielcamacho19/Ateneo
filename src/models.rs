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
    #[serde(default)]
    pub profile: Option<StudentProfile>,
    #[serde(default)]
    pub friends: Vec<Friend>,
    #[serde(default)]
    pub study_groups: Vec<StudyGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRestoreSummary {
    pub semesters: usize,
    pub courses: usize,
    pub schedule_blocks: usize,
    pub events: usize,
    pub grade_items: usize,
    pub tasks: usize,
    pub study_sessions: usize,
    pub notes: usize,
    pub flashcards: usize,
    pub friends: usize,
    pub study_groups: usize,
}

// =============================================================================
// Social, Friends, Common Free Slots, Live Study Rooms & Study Packs
// =============================================================================

pub fn default_schedule_visibility() -> String {
    "friends".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentProfile {
    pub name: String,
    pub friend_code: String,
    pub university: String,
    pub major: String,
    pub avatar_color: String,
    pub status: String, // "disponible" | "estudiando" | "en_clase" | "ocupado"
    pub status_message: String,
    pub weekly_goal_minutes: i32,
    #[serde(default = "default_schedule_visibility")]
    pub schedule_visibility: String, // "friends" | "busy_only" | "private"
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProfileRequest {
    pub name: Option<String>,
    pub university: Option<String>,
    pub major: Option<String>,
    pub avatar_color: Option<String>,
    pub status: Option<String>,
    pub status_message: Option<String>,
    pub weekly_goal_minutes: Option<i32>,
    pub schedule_visibility: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendScheduleBlock {
    pub id: String,
    pub friend_id: String,
    pub title: String,
    pub course_code: String,
    pub day_of_week: u8, // 1=Lun .. 7=Dom
    pub start_time: String,
    pub end_time: String,
    pub room: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFriendBlockRequest {
    pub title: String,
    pub course_code: Option<String>,
    pub day_of_week: u8,
    pub start_time: String,
    pub end_time: String,
    pub room: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Friend {
    pub id: String,
    pub name: String,
    pub friend_code: String,
    pub university: String,
    pub major: String,
    pub avatar_color: String,
    pub status: String, // "disponible" | "estudiando" | "en_clase" | "ocupado"
    pub status_message: String,
    pub weekly_study_minutes: i32,
    pub streak_days: i32,
    pub is_favorite: bool,
    pub notes: String,
    #[serde(default)]
    pub linked_user_id: Option<String>,
    #[serde(default)]
    pub linked_username: Option<String>,
    #[serde(default = "default_schedule_visibility")]
    pub schedule_visibility: String,
    #[serde(default = "default_level_one")]
    pub level: i32,
    #[serde(default = "default_pet_gato")]
    pub pet_id: String,
    #[serde(default = "default_none_str")]
    pub equipped_frame: String,
    #[serde(default = "default_none_str")]
    pub equipped_title: String,
    pub blocks: Vec<FriendScheduleBlock>,
    pub created_at: String,
}

fn default_level_one() -> i32 {
    1
}

fn default_pet_gato() -> String {
    "gato".to_string()
}

fn default_none_str() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFriendRequest {
    pub name: String,
    pub friend_code: Option<String>,
    pub university: Option<String>,
    pub major: Option<String>,
    pub avatar_color: Option<String>,
    pub status: Option<String>,
    pub status_message: Option<String>,
    pub weekly_study_minutes: Option<i32>,
    pub streak_days: Option<i32>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub blocks: Option<Vec<CreateFriendBlockRequest>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateFriendRequest {
    pub name: Option<String>,
    pub university: Option<String>,
    pub major: Option<String>,
    pub avatar_color: Option<String>,
    pub status: Option<String>,
    pub status_message: Option<String>,
    pub weekly_study_minutes: Option<i32>,
    pub streak_days: Option<i32>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub blocks: Option<Vec<CreateFriendBlockRequest>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendShareBlock {
    pub title: String,
    pub course_code: String,
    pub day_of_week: u8,
    pub start_time: String,
    pub end_time: String,
    pub room: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendSharePayload {
    pub version: u8,
    pub name: String,
    pub friend_code: String,
    pub university: String,
    pub major: String,
    pub avatar_color: String,
    pub status: String,
    pub status_message: String,
    pub weekly_study_minutes: i32,
    pub streak_days: i32,
    pub blocks: Vec<FriendShareBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareCardResponse {
    pub token: String,
    pub share_url: String,
    pub qr_svg: Option<String>,
    pub payload: FriendSharePayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportFriendTokenRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialMatchRequest {
    pub friend_ids: Vec<String>,
    pub min_minutes: Option<i32>,
    pub include_sunday: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonFreeSlot {
    pub day_of_week: u8,
    pub day_name: String,
    pub start_time: String,
    pub end_time: String,
    pub duration_minutes: i32,
    pub kind: String, // "almuerzo" | "estudio" | "cafe"
    pub label: String,
    pub score: i32,
    pub participant_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedCourseMatch {
    pub friend_id: String,
    pub friend_name: String,
    pub friend_color: String,
    pub course_name: String,
    pub course_code: String,
    pub same_slot: bool,
    pub slot_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialMatchResponse {
    pub selected_friends: Vec<Friend>,
    pub common_free_slots: Vec<CommonFreeSlot>,
    pub top_recommendations: Vec<CommonFreeSlot>,
    pub shared_courses: Vec<SharedCourseMatch>,
    pub total_common_free_hours: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleMeetupRequest {
    pub title: String,
    pub day_of_week: Option<u8>,
    pub event_date: Option<String>, // YYYY-MM-DD
    pub start_time: String,
    pub end_time: String,
    pub location: Option<String>,
    pub category: Option<String>,
    pub friend_ids: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetupResponse {
    pub event: AcademicEvent,
    pub calendar_links: CalendarSyncLinks,
    pub whatsapp_text: String,
    pub whatsapp_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupDeliverable {
    pub id: String,
    pub group_id: String,
    pub title: String,
    pub assignee_name: String,
    pub assignee_color: String,
    pub due_date: Option<String>,
    pub done: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyGroup {
    pub id: String,
    pub name: String,
    pub course_name: String,
    pub description: String,
    pub color: String,
    pub member_names: Vec<String>,
    pub due_date: Option<String>,
    pub meeting_spot: String,
    pub deliverables: Vec<GroupDeliverable>,
    pub progress_percent: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStudyGroupRequest {
    pub name: String,
    pub course_name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub member_names: Vec<String>,
    pub due_date: Option<String>,
    pub meeting_spot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDeliverableRequest {
    pub title: String,
    pub assignee_name: String,
    pub assignee_color: Option<String>,
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDeliverableRequest {
    pub title: Option<String>,
    pub assignee_name: Option<String>,
    pub due_date: Option<String>,
    pub done: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomParticipant {
    pub name: String,
    pub avatar_color: String,
    pub status: String, // "enfocado" | "descanso" | "listo"
    pub goal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomMessage {
    pub id: String,
    pub room_id: String,
    pub sender_name: String,
    pub sender_color: String,
    pub kind: String, // "chat" | "reaction" | "system" | "pack"
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomGoal {
    pub id: String,
    pub room_id: String,
    pub owner_name: String,
    pub text: String,
    pub done: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyRoom {
    pub id: String,
    pub code: String,
    pub name: String,
    pub course_name: String,
    pub host_name: String,
    pub timer_state: String, // "idle" | "focus" | "break"
    pub timer_duration_secs: i32,
    pub timer_started_at: Option<String>, // RFC3339
    pub timer_remaining_secs: i32,
    pub participants: Vec<RoomParticipant>,
    pub messages: Vec<RoomMessage>,
    pub goals: Vec<RoomGoal>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStudyRoomRequest {
    pub name: String,
    pub course_name: Option<String>,
    pub duration_minutes: Option<i32>,
    pub invited_friends: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomTimerActionRequest {
    pub action: String, // "start_focus" | "start_break" | "pause" | "reset"
    pub duration_minutes: Option<i32>,
    pub actor_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostRoomMessageRequest {
    pub sender_name: Option<String>,
    pub sender_color: Option<String>,
    pub kind: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddRoomGoalRequest {
    pub owner_name: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleRoomGoalRequest {
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomJoinRequest {
    pub name: String,
    pub avatar_color: Option<String>,
    pub goal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialRealtimeEvent {
    pub event_type: String, // "room_updated" | "message" | "reaction" | "nudge" | "timer"
    pub room_id: Option<String>,
    pub payload: serde_json::Value,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyPackNote {
    pub title: String,
    pub course_name: String,
    pub content: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyPackCard {
    pub course_name: String,
    pub front: String,
    pub back: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyPackPayload {
    pub version: u8,
    pub title: String,
    pub author_name: String,
    pub course_name: String,
    pub notes: Vec<StudyPackNote>,
    pub flashcards: Vec<StudyPackCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportStudyPackRequest {
    pub title: Option<String>,
    pub course_name: Option<String>,
    pub note_ids: Option<Vec<String>>,
    pub flashcard_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportStudyPackResponse {
    pub token: String,
    pub payload: StudyPackPayload,
    pub qr_svg: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportStudyPackRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportStudyPackResult {
    pub title: String,
    pub author_name: String,
    pub notes_imported: usize,
    pub flashcards_imported: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub id: String,
    pub name: String,
    pub avatar_color: String,
    pub is_me: bool,
    pub status: String,
    pub status_message: String,
    pub weekly_study_minutes: i32,
    pub streak_days: i32,
    #[serde(default = "default_level_one")]
    pub level: i32,
    #[serde(default = "default_pet_gato")]
    pub pet_id: String,
    #[serde(default = "default_none_str")]
    pub equipped_frame: String,
    #[serde(default = "default_none_str")]
    pub equipped_title: String,
    pub rank: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialOverview {
    pub profile: StudentProfile,
    pub friends: Vec<Friend>,
    pub study_groups: Vec<StudyGroup>,
    pub study_rooms: Vec<StudyRoom>,
    pub leaderboard: Vec<LeaderboardEntry>,
    pub free_right_now: Vec<Friend>,
    #[serde(default)]
    pub friend_circles: Vec<FriendCircle>,
    #[serde(default)]
    pub assignments: Vec<FriendAssignment>,
}

// =============================================================================
// Auth, Semester Summaries, Friend Circles & Social Schedule Assignments
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub university: String,
    pub major: String,
    pub avatar_color: String,
    pub friend_code: String,
    pub schedule_visibility: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub user: Option<AuthUser>,
    pub has_accounts: bool,
    pub has_local_default_data: bool,
    pub registered_usernames: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub display_name: Option<String>,
    pub university: Option<String>,
    pub major: Option<String>,
    pub claim_local_data: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSessionResponse {
    pub user: AuthUser,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicUserCard {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub university: String,
    pub major: String,
    pub avatar_color: String,
    pub friend_code: String,
    pub schedule_visibility: String,
    pub status: String,
    pub status_message: String,
    pub blocks_count: usize,
    pub already_friend: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicScheduleResponse {
    pub user: PublicUserCard,
    pub semester_name: String,
    pub blocks: Vec<FriendScheduleBlock>,
    pub free_slots: Vec<CommonFreeSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectUserFriendRequest {
    pub user_id_or_username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemesterSummary {
    pub semester: Semester,
    pub block_count: usize,
    pub course_count: usize,
    pub event_count: usize,
    pub weekly_hours: f64,
    pub total_credits: f64,
    pub days_counts: [usize; 7],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearScheduleResponse {
    pub semester_id: String,
    pub deleted_blocks: usize,
    pub deleted_courses: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateSemesterRequest {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub copy_courses: Option<bool>,
    pub copy_schedule: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendCircle {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub friend_ids: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFriendCircleRequest {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub friend_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateFriendCircleRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub friend_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignmentParticipant {
    pub name: String,
    pub friend_id: Option<String>,
    pub user_id: Option<String>,
    pub avatar_color: String,
    pub status: String, // "confirmado" | "pendiente" | "rechazado"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendAssignment {
    pub id: String,
    pub owner_user_id: String,
    pub creator_name: String,
    pub title: String,
    pub purpose: String, // "socializar" | "trabajo" | "estudio"
    pub day_of_week: u8,
    pub event_date: String,
    pub start_time: String,
    pub end_time: String,
    pub location: String,
    pub notes: String,
    pub recurrence: String, // "once" | "weekly"
    pub friend_ids: Vec<String>,
    pub participants: Vec<AssignmentParticipant>,
    pub add_to_schedule: bool,
    pub event_id: Option<String>,
    pub schedule_block_id: Option<String>,
    pub color: String,
    #[serde(default)]
    pub is_incoming: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFriendAssignmentRequest {
    pub title: String,
    pub purpose: Option<String>, // "socializar" | "trabajo" | "estudio"
    pub day_of_week: Option<u8>,
    pub event_date: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub recurrence: Option<String>, // "once" | "weekly"
    pub friend_ids: Vec<String>,
    pub add_to_schedule: Option<bool>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespondAssignmentRequest {
    pub status: String, // "confirmado" | "pendiente" | "rechazado"
    pub participant_name: Option<String>,
    pub add_to_my_schedule: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FriendAssignmentResponse {
    pub assignment: FriendAssignment,
    pub calendar_links: CalendarSyncLinks,
    pub whatsapp_text: String,
    pub whatsapp_url: String,
}

// =============================================================================
// Academic Analytics, Heatmap, Streak & Smart Study Planner
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyHeatmapDay {
    pub date: String, // YYYY-MM-DD
    pub minutes: i32,
    pub level: u8, // 0..=4
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicAlert {
    pub severity: String, // "danger" | "warn" | "info"
    pub title: String,
    pub detail: String,
    pub action_route: String,
    pub action_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyPlanSuggestion {
    pub event_date: String,
    pub day_name: String,
    pub start_time: String,
    pub end_time: String,
    pub duration_minutes: i32,
    pub course_id: Option<String>,
    pub course_name: String,
    pub target_event_title: String,
    pub reason: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicAnalytics {
    pub health_score: i32,
    pub health_label: String,
    pub current_streak_days: i32,
    pub longest_streak_days: i32,
    pub total_study_minutes_84d: i32,
    pub weekly_goal_minutes: i32,
    pub weekly_study_minutes: i32,
    pub heatmap: Vec<StudyHeatmapDay>,
    pub alerts: Vec<AcademicAlert>,
    pub study_plan: Vec<StudyPlanSuggestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub lan_ip: Option<String>,
    pub base_url: String,
    pub lan_url: Option<String>,
    pub lan_qr_svg: Option<String>,
}

// =============================================================================
// University Course Catalog (Pontificia Universidad Javeriana)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogCourse {
    pub id: String,
    pub university: String,
    pub career_code: String,
    pub career: String,
    pub course_id: String,
    pub catalog_nbr: String,
    pub name: String,
    pub acad_org_code: String,
    pub acad_org: String,
    pub credits: f64,
    pub offer_nbr: String,
    pub is_open: bool,
    #[serde(default)]
    pub already_enrolled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFacetCount {
    pub code: String,
    pub name: String,
    pub count: usize,
    pub open_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogMeta {
    pub university: String,
    pub source: String,
    pub total_courses: usize,
    pub open_courses: usize,
    pub closed_courses: usize,
    pub careers: Vec<CatalogFacetCount>,
    pub academic_orgs: Vec<CatalogFacetCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogSearchResponse {
    pub total_matches: usize,
    pub page: usize,
    pub page_size: usize,
    pub total_pages: usize,
    pub items: Vec<CatalogCourse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollCatalogRequest {
    pub catalog_id: String,
    pub professor: Option<String>,
    pub room: Option<String>,
    pub target_grade: Option<f64>,
    pub max_absences: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollCatalogBatchRequest {
    pub catalog_ids: Vec<String>,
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

// =============================================================================
// Gamification: Streaks, Coins, Quests, Shop, Lofi Pet, Achievements & Arcade
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamificationProfile {
    pub xp: i32,
    pub level: i32,
    pub rank_title: String,
    pub xp_in_level: i32,
    pub xp_for_next_level: i32,
    pub progress_pct: i32,
    pub coins: i32,
    pub streak_days: i32,
    pub longest_streak: i32,
    pub last_active_date: Option<String>,
    pub streak_active_today: bool,
    pub streak_at_risk: bool,
    pub streak_freezes: i32,
    pub streak_frozen_dates: Vec<String>,
    pub arcade_bonus_tokens: i32,
    pub daily_arcade_full_plays: i32,
    pub daily_arcade_cap: i32,
    pub xp_boost_remaining: i32,
    pub equipped_pet: String,
    pub equipped_accessory: String,
    pub equipped_frame: String,
    pub equipped_title: String,
    pub equipped_title_label: String,
    pub equipped_scene: String,
    pub total_pomodoros: i32,
    pub total_tasks_done: i32,
    pub total_flashcards_reviewed: i32,
    pub total_games_played: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreakMilestone {
    pub days: i32,
    pub title: String,
    pub icon: String,
    pub reward_coins: i32,
    pub reached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestItem {
    pub id: String,
    pub period: String, // "daily" | "weekly"
    pub period_key: String,
    pub code: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub target: i32,
    pub progress: i32,
    pub reward_xp: i32,
    pub reward_coins: i32,
    pub completed: bool,
    pub claimed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementItem {
    pub code: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub rarity: String, // "comun" | "raro" | "epico" | "legendario"
    pub target: i32,
    pub progress: i32,
    pub unlocked: bool,
    pub unlocked_at: Option<String>,
    pub reward_coins: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopCatalogItem {
    pub id: String,
    pub category: String, // "pet" | "accessory" | "frame" | "title" | "scene" | "consumable"
    pub name: String,
    pub description: String,
    pub price_coins: i32,
    pub icon: String,
    pub preview_meta: String,
    pub owned: bool,
    pub equipped: bool,
    pub stackable: bool,
    pub quantity: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckinDayReward {
    pub day: i32,
    pub label: String,
    pub coins: i32,
    pub xp: i32,
    pub bonus_freeze: bool,
    pub is_golden: bool,
    pub claimed: bool,
    pub is_today_target: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyCheckinState {
    pub cycle_day: i32, // 1..=7
    pub claimed_today: bool,
    pub total_checkins: i32,
    pub days: Vec<CheckinDayReward>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinigameBestScore {
    pub game_id: String,
    pub best_score: i32,
    pub best_combo: i32,
    pub best_accuracy: i32,
    pub plays_count: i32,
    pub wins_count: i32,
    pub last_played_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyWordleState {
    pub date: String,
    pub completed: bool,
    pub won: bool,
    pub attempts: i32,
    pub guesses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquadChallengeState {
    pub week_key: String,
    pub title: String,
    pub description: String,
    pub target_minutes: i32,
    pub current_minutes: i32,
    pub progress_pct: i32,
    pub participants_count: usize,
    pub reward_coins: i32,
    pub reward_xp: i32,
    pub completed: bool,
    pub claimed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamificationOverview {
    pub local_date: String,
    pub profile: GamificationProfile,
    pub streak_milestones: Vec<StreakMilestone>,
    pub quests: Vec<QuestItem>,
    pub achievements: Vec<AchievementItem>,
    pub shop: Vec<ShopCatalogItem>,
    pub checkin: DailyCheckinState,
    pub minigame_bests: Vec<MinigameBestScore>,
    pub wordle_today: DailyWordleState,
    pub squad_challenge: SquadChallengeState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardEventResult {
    pub delta_xp: i32,
    pub delta_coins: i32,
    pub bonus_applied: bool,
    pub capped_arcade_reward: bool,
    pub leveled_up: bool,
    pub new_level: i32,
    pub new_rank_title: String,
    pub streak_extended: bool,
    pub streak_milestone_hit: Option<StreakMilestone>,
    pub unlocked_achievements: Vec<AchievementItem>,
    pub message: String,
    pub overview: GamificationOverview,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishMinigameRequest {
    pub game_id: String, // "combo_rush" | "memory_lofi" | "mental_sprint" | "cafe_typing" | "campus_wordle"
    pub score: i32,
    pub accuracy: Option<i32>,
    pub max_combo: Option<i32>,
    pub moves: Option<i32>,
    pub won: Option<bool>,
    pub duration_secs: Option<i32>,
    pub use_bonus_token: Option<bool>,
    pub wordle_guesses: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuyShopItemRequest {
    pub item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquipItemRequest {
    pub category: String, // "pet" | "accessory" | "frame" | "title" | "scene"
    pub item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordActivityRequest {
    pub action: String, // "pomodoro" | "task" | "flashcard" | "sprint_roulette" | "room_study"
    pub minutes: Option<i32>,
    pub double_reward: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyWrappedSummary {
    pub student_name: String,
    pub semester_name: String,
    pub week_label: String,
    pub weekly_study_minutes: i32,
    pub streak_days: i32,
    pub longest_streak: i32,
    pub level: i32,
    pub rank_title: String,
    pub coins: i32,
    pub top_course_name: String,
    pub top_course_minutes: i32,
    pub tasks_done_total: i32,
    pub games_played_total: i32,
    pub equipped_pet: String,
    pub equipped_accessory: String,
    pub equipped_frame: String,
    pub tagline: String,
    pub vibe_badge: String,
}
