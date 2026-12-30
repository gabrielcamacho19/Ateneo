mod auth_store;
mod catalog_store;
mod gamification_store;
mod social_store;

use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{Datelike, Duration, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    parse_hhmm_to_minutes, pick_course_color, weekday_name_es, AcademicEvent,
    AcademicOverviewGrades, AcademicTask, BulkImportScheduleRequest, ChecklistItem,
    ClearScheduleResponse, ConflictInfo, Course, CourseStudyStat, CreateCourseRequest,
    CreateEventRequest, CreateFlashcardRequest, CreateGradeItemRequest,
    CreateScheduleBlockRequest, CreateSemesterRequest, CreateStudySessionRequest,
    CreateTaskRequest, DashboardSnapshot, DuplicateSemesterRequest, Flashcard, FullBackupPayload,
    GradeItem, NextClassInfo, NotificationItem, NotificationPreferences, ScheduleBlock, Semester,
    SemesterSummary, StudyNote, StudySession, UpdateCourseRequest, UpdateEventRequest,
    UpdateGradeItemRequest, UpdateNotificationPrefsRequest, UpdateTaskRequest, UpsertNoteRequest,
    VoiceCapture,
};
use crate::study::{apply_sm2_review, compute_academic_overview};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    user_id: String,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> AppResult<Self> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AppError::Internal(format!("No se pudo crear directorio DB: {e}")))?;
            }
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            user_id: "default".to_string(),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            user_id: "default".to_string(),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn for_user(&self, user_id: impl Into<String>) -> Self {
        Self {
            conn: self.conn.clone(),
            user_id: user_id.into(),
        }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub(super) fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Internal("Lock de base de datos envenenado".into()))
    }

    fn init_schema(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS semesters (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                start_date TEXT NOT NULL,
                end_date TEXT NOT NULL,
                timezone TEXT NOT NULL DEFAULT 'America/Bogota',
                grade_scale_max REAL NOT NULL DEFAULT 5.0,
                passing_grade REAL NOT NULL DEFAULT 3.0,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS courses (
                id TEXT PRIMARY KEY,
                semester_id TEXT NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
                code TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                professor TEXT NOT NULL DEFAULT '',
                room TEXT NOT NULL DEFAULT '',
                credits REAL NOT NULL DEFAULT 3.0,
                color TEXT NOT NULL DEFAULT '#1E4D6B',
                absences INTEGER NOT NULL DEFAULT 0,
                max_absences INTEGER NOT NULL DEFAULT 8,
                target_grade REAL NOT NULL DEFAULT 4.2,
                notes_summary TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS schedule_blocks (
                id TEXT PRIMARY KEY,
                semester_id TEXT NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                course_code TEXT NOT NULL DEFAULT '',
                day_of_week INTEGER NOT NULL CHECK(day_of_week BETWEEN 1 AND 7),
                start_time TEXT NOT NULL,
                end_time TEXT NOT NULL,
                room TEXT NOT NULL DEFAULT '',
                professor TEXT NOT NULL DEFAULT '',
                block_type TEXT NOT NULL DEFAULT 'clase',
                color TEXT NOT NULL DEFAULT '#1E4D6B',
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                semester_id TEXT NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                course_name TEXT NOT NULL DEFAULT '',
                category TEXT NOT NULL DEFAULT 'otro',
                event_date TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT NOT NULL,
                location TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                priority TEXT NOT NULL DEFAULT 'media',
                recurrence_rule TEXT,
                reminder_minutes_json TEXT NOT NULL DEFAULT '[60, 15]',
                weight_percent REAL,
                source TEXT NOT NULL DEFAULT 'manual',
                original_transcript TEXT,
                audio_url TEXT,
                completed INTEGER NOT NULL DEFAULT 0,
                color TEXT NOT NULL DEFAULT '#C84B31',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS voice_captures (
                id TEXT PRIMARY KEY,
                transcript TEXT NOT NULL,
                audio_filename TEXT,
                audio_url TEXT,
                duration_secs REAL,
                event_id TEXT REFERENCES events(id) ON DELETE SET NULL,
                parsed_summary TEXT NOT NULL DEFAULT '',
                confidence REAL NOT NULL DEFAULT 0.9,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS grade_items (
                id TEXT PRIMARY KEY,
                course_id TEXT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                weight_percent REAL NOT NULL,
                score REAL,
                max_score REAL NOT NULL DEFAULT 5.0,
                due_date TEXT,
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                semester_id TEXT NOT NULL REFERENCES semesters(id) ON DELETE CASCADE,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                course_name TEXT NOT NULL DEFAULT '',
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'todo',
                priority TEXT NOT NULL DEFAULT 'media',
                due_date TEXT,
                due_time TEXT,
                estimated_minutes INTEGER NOT NULL DEFAULT 60,
                checklist_json TEXT NOT NULL DEFAULT '[]',
                color TEXT NOT NULL DEFAULT '#1E4D6B',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS study_sessions (
                id TEXT PRIMARY KEY,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                course_name TEXT NOT NULL DEFAULT 'Estudio general',
                mode TEXT NOT NULL DEFAULT 'pomodoro',
                duration_minutes INTEGER NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                completed_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                course_name TEXT NOT NULL DEFAULT 'General',
                title TEXT NOT NULL,
                content TEXT NOT NULL DEFAULT '',
                tags_json TEXT NOT NULL DEFAULT '[]',
                pinned INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS flashcards (
                id TEXT PRIMARY KEY,
                course_id TEXT REFERENCES courses(id) ON DELETE SET NULL,
                course_name TEXT NOT NULL DEFAULT 'General',
                front TEXT NOT NULL,
                back TEXT NOT NULL,
                repetitions INTEGER NOT NULL DEFAULT 0,
                ease_factor REAL NOT NULL DEFAULT 2.5,
                interval_days INTEGER NOT NULL DEFAULT 0,
                next_review TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS notification_prefs (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                enabled INTEGER NOT NULL DEFAULT 1,
                sound_enabled INTEGER NOT NULL DEFAULT 1,
                class_lead_minutes_json TEXT NOT NULL DEFAULT '[15, 5]',
                exam_lead_minutes_json TEXT NOT NULL DEFAULT '[1440, 120, 30]',
                task_lead_minutes_json TEXT NOT NULL DEFAULT '[1440, 120]',
                quiet_hours_start TEXT DEFAULT '22:30',
                quiet_hours_end TEXT DEFAULT '06:30',
                timezone TEXT NOT NULL DEFAULT 'America/Bogota',
                calendar_feed_token TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS notifications (
                id TEXT PRIMARY KEY,
                dedup_key TEXT UNIQUE,
                kind TEXT NOT NULL,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                scheduled_for TEXT NOT NULL,
                lead_minutes INTEGER NOT NULL DEFAULT 0,
                reference_id TEXT,
                read INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS student_profile (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                name TEXT NOT NULL DEFAULT 'Estudiante Ateneo',
                friend_code TEXT NOT NULL,
                university TEXT NOT NULL DEFAULT 'Universidad',
                major TEXT NOT NULL DEFAULT 'Ingeniería de Sistemas',
                avatar_color TEXT NOT NULL DEFAULT '#1E4D6B',
                status TEXT NOT NULL DEFAULT 'disponible',
                status_message TEXT NOT NULL DEFAULT 'Enfocado en el semestre',
                weekly_goal_minutes INTEGER NOT NULL DEFAULT 300,
                social_seeded INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS friends (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                friend_code TEXT NOT NULL DEFAULT '',
                university TEXT NOT NULL DEFAULT '',
                major TEXT NOT NULL DEFAULT '',
                avatar_color TEXT NOT NULL DEFAULT '#2D6A4F',
                status TEXT NOT NULL DEFAULT 'disponible',
                status_message TEXT NOT NULL DEFAULT '',
                weekly_study_minutes INTEGER NOT NULL DEFAULT 0,
                streak_days INTEGER NOT NULL DEFAULT 0,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS friend_blocks (
                id TEXT PRIMARY KEY,
                friend_id TEXT NOT NULL REFERENCES friends(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                course_code TEXT NOT NULL DEFAULT '',
                day_of_week INTEGER NOT NULL CHECK(day_of_week BETWEEN 1 AND 7),
                start_time TEXT NOT NULL,
                end_time TEXT NOT NULL,
                room TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT '#1E4D6B'
            );

            CREATE TABLE IF NOT EXISTS study_groups (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                course_name TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT '#1E4D6B',
                member_names_json TEXT NOT NULL DEFAULT '[]',
                due_date TEXT,
                meeting_spot TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS group_deliverables (
                id TEXT PRIMARY KEY,
                group_id TEXT NOT NULL REFERENCES study_groups(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                assignee_name TEXT NOT NULL DEFAULT 'Yo',
                assignee_color TEXT NOT NULL DEFAULT '#1E4D6B',
                due_date TEXT,
                done INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS study_rooms (
                id TEXT PRIMARY KEY,
                code TEXT NOT NULL UNIQUE,
                name TEXT NOT NULL,
                course_name TEXT NOT NULL DEFAULT 'Estudio general',
                host_name TEXT NOT NULL DEFAULT 'Yo',
                timer_state TEXT NOT NULL DEFAULT 'idle',
                timer_duration_secs INTEGER NOT NULL DEFAULT 1500,
                timer_started_at TEXT,
                timer_remaining_secs INTEGER NOT NULL DEFAULT 1500,
                participants_json TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS room_messages (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL REFERENCES study_rooms(id) ON DELETE CASCADE,
                sender_name TEXT NOT NULL,
                sender_color TEXT NOT NULL DEFAULT '#1E4D6B',
                kind TEXT NOT NULL DEFAULT 'chat',
                body TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS room_goals (
                id TEXT PRIMARY KEY,
                room_id TEXT NOT NULL REFERENCES study_rooms(id) ON DELETE CASCADE,
                owner_name TEXT NOT NULL,
                text TEXT NOT NULL,
                done INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS catalog_courses (
                id TEXT PRIMARY KEY,
                university TEXT NOT NULL DEFAULT 'Pontificia Universidad Javeriana',
                career_code TEXT NOT NULL,
                career TEXT NOT NULL,
                course_id TEXT NOT NULL,
                catalog_nbr TEXT NOT NULL,
                name TEXT NOT NULL,
                acad_org_code TEXT NOT NULL,
                acad_org TEXT NOT NULL,
                credits REAL NOT NULL DEFAULT 0.0,
                offer_nbr TEXT NOT NULL DEFAULT '1',
                is_open INTEGER NOT NULL DEFAULT 1,
                search_norm TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_catalog_career ON catalog_courses(career_code);
            CREATE INDEX IF NOT EXISTS idx_catalog_org ON catalog_courses(acad_org_code);
            CREATE INDEX IF NOT EXISTS idx_catalog_open ON catalog_courses(is_open);
            CREATE INDEX IF NOT EXISTS idx_catalog_course_id ON catalog_courses(course_id);

            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                username_lower TEXT NOT NULL UNIQUE,
                display_name TEXT NOT NULL,
                university TEXT NOT NULL DEFAULT '',
                major TEXT NOT NULL DEFAULT '',
                avatar_color TEXT NOT NULL DEFAULT '#1E4D6B',
                friend_code TEXT NOT NULL UNIQUE,
                schedule_visibility TEXT NOT NULL DEFAULT 'friends',
                password_salt TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);

            CREATE TABLE IF NOT EXISTS user_profiles (
                user_id TEXT PRIMARY KEY,
                name TEXT NOT NULL DEFAULT 'Estudiante Ateneo',
                friend_code TEXT NOT NULL,
                university TEXT NOT NULL DEFAULT 'Universidad',
                major TEXT NOT NULL DEFAULT 'Ingeniería de Sistemas',
                avatar_color TEXT NOT NULL DEFAULT '#1E4D6B',
                status TEXT NOT NULL DEFAULT 'disponible',
                status_message TEXT NOT NULL DEFAULT 'Enfocado en el semestre',
                weekly_goal_minutes INTEGER NOT NULL DEFAULT 300,
                schedule_visibility TEXT NOT NULL DEFAULT 'friends',
                social_seeded INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS friend_circles (
                id TEXT PRIMARY KEY,
                owner_user_id TEXT NOT NULL DEFAULT 'default',
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT '#1E4D6B',
                friend_ids_json TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_friend_circles_owner ON friend_circles(owner_user_id);

            CREATE TABLE IF NOT EXISTS friend_assignments (
                id TEXT PRIMARY KEY,
                owner_user_id TEXT NOT NULL DEFAULT 'default',
                creator_name TEXT NOT NULL DEFAULT 'Yo',
                title TEXT NOT NULL,
                purpose TEXT NOT NULL DEFAULT 'socializar',
                day_of_week INTEGER NOT NULL CHECK(day_of_week BETWEEN 1 AND 7),
                event_date TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT NOT NULL,
                location TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                recurrence TEXT NOT NULL DEFAULT 'once',
                friend_ids_json TEXT NOT NULL DEFAULT '[]',
                participant_user_ids_json TEXT NOT NULL DEFAULT '[]',
                participants_json TEXT NOT NULL DEFAULT '[]',
                add_to_schedule INTEGER NOT NULL DEFAULT 1,
                event_id TEXT,
                schedule_block_id TEXT,
                color TEXT NOT NULL DEFAULT '#2D6A4F',
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_friend_assignments_owner ON friend_assignments(owner_user_id);

            CREATE TABLE IF NOT EXISTS user_gamification (
                user_id TEXT PRIMARY KEY,
                xp INTEGER NOT NULL DEFAULT 0,
                coins INTEGER NOT NULL DEFAULT 80,
                streak_days INTEGER NOT NULL DEFAULT 0,
                longest_streak INTEGER NOT NULL DEFAULT 0,
                last_active_date TEXT,
                streak_freezes INTEGER NOT NULL DEFAULT 1,
                streak_frozen_dates_json TEXT NOT NULL DEFAULT '[]',
                arcade_bonus_tokens INTEGER NOT NULL DEFAULT 1,
                daily_arcade_date TEXT,
                daily_arcade_full_plays INTEGER NOT NULL DEFAULT 0,
                xp_boost_remaining INTEGER NOT NULL DEFAULT 0,
                equipped_pet TEXT NOT NULL DEFAULT 'gato',
                equipped_accessory TEXT NOT NULL DEFAULT 'none',
                equipped_frame TEXT NOT NULL DEFAULT 'none',
                equipped_title TEXT NOT NULL DEFAULT 'none',
                equipped_scene TEXT NOT NULL DEFAULT 'sunset_window',
                total_pomodoros INTEGER NOT NULL DEFAULT 0,
                total_tasks_done INTEGER NOT NULL DEFAULT 0,
                total_flashcards_reviewed INTEGER NOT NULL DEFAULT 0,
                total_games_played INTEGER NOT NULL DEFAULT 0,
                squad_claimed_week TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS daily_quests (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                period TEXT NOT NULL,
                period_key TEXT NOT NULL,
                code TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                icon TEXT NOT NULL,
                target INTEGER NOT NULL,
                progress INTEGER NOT NULL DEFAULT 0,
                reward_xp INTEGER NOT NULL,
                reward_coins INTEGER NOT NULL,
                claimed INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                UNIQUE(user_id, period, period_key, code)
            );
            CREATE INDEX IF NOT EXISTS idx_daily_quests_user ON daily_quests(user_id, period_key);

            CREATE TABLE IF NOT EXISTS user_achievements (
                user_id TEXT NOT NULL,
                code TEXT NOT NULL,
                unlocked_at TEXT NOT NULL,
                PRIMARY KEY (user_id, code)
            );

            CREATE TABLE IF NOT EXISTS user_inventory (
                user_id TEXT NOT NULL,
                item_id TEXT NOT NULL,
                category TEXT NOT NULL,
                quantity INTEGER NOT NULL DEFAULT 1,
                acquired_at TEXT NOT NULL,
                PRIMARY KEY (user_id, item_id)
            );

            CREATE TABLE IF NOT EXISTS minigame_scores (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                game_id TEXT NOT NULL,
                score INTEGER NOT NULL,
                accuracy INTEGER NOT NULL DEFAULT 0,
                max_combo INTEGER NOT NULL DEFAULT 0,
                moves INTEGER NOT NULL DEFAULT 0,
                won INTEGER NOT NULL DEFAULT 1,
                duration_secs INTEGER NOT NULL DEFAULT 0,
                played_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_minigame_scores_user ON minigame_scores(user_id, game_id);

            CREATE TABLE IF NOT EXISTS daily_checkins (
                user_id TEXT NOT NULL,
                checkin_date TEXT NOT NULL,
                cycle_day INTEGER NOT NULL,
                coins_awarded INTEGER NOT NULL,
                xp_awarded INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                PRIMARY KEY (user_id, checkin_date)
            );

            CREATE TABLE IF NOT EXISTS daily_wordle_runs (
                user_id TEXT NOT NULL,
                wordle_date TEXT NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0,
                won INTEGER NOT NULL DEFAULT 0,
                attempts INTEGER NOT NULL DEFAULT 0,
                guesses_json TEXT NOT NULL DEFAULT '[]',
                updated_at TEXT NOT NULL,
                PRIMARY KEY (user_id, wordle_date)
            );
            "#,
        )?;

        // Safe additive column migrations for existing databases
        ensure_column(&conn, "semesters", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "friends", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "friends", "linked_user_id", "TEXT")?;
        ensure_column(&conn, "study_groups", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "study_rooms", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "study_sessions", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "notes", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "flashcards", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "voice_captures", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "notifications", "owner_user_id", "TEXT NOT NULL DEFAULT 'default'")?;
        ensure_column(&conn, "student_profile", "schedule_visibility", "TEXT NOT NULL DEFAULT 'friends'")?;

        // Ensure default student_profile row exists
        let prof_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM student_profile WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        if prof_count == 0 {
            let fcode = format!("ATENEO-{}", generate_token(4).to_uppercase());
            conn.execute(
                "INSERT INTO student_profile (id, friend_code) VALUES (1, ?1)",
                params![fcode],
            )?;
        }

        // Sync default profile into user_profiles('default') if absent
        let def_up: i64 = conn.query_row(
            "SELECT COUNT(*) FROM user_profiles WHERE user_id = 'default'",
            [],
            |r| r.get(0),
        )?;
        if def_up == 0 {
            conn.execute(
                r#"INSERT INTO user_profiles
                   (user_id, name, friend_code, university, major, avatar_color, status, status_message, weekly_goal_minutes, schedule_visibility, social_seeded)
                   SELECT 'default', name, friend_code, university, major, avatar_color, status, status_message, weekly_goal_minutes, schedule_visibility, social_seeded
                   FROM student_profile WHERE id = 1"#,
                [],
            )?;
        }

        // Ensure default notification_prefs row exists
        let pref_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM notification_prefs WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        if pref_count == 0 {
            let token = generate_token(24);
            conn.execute(
                "INSERT INTO notification_prefs (id, calendar_feed_token) VALUES (1, ?1)",
                params![token],
            )?;
        }

        // Ensure an active semester exists for default workspace
        let sem_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM semesters WHERE owner_user_id = 'default'",
            [],
            |r| r.get(0),
        )?;
        if sem_count == 0 {
            let now = Utc::now();
            let start = now.date_naive() - Duration::days(14);
            let end = start + Duration::days(126);
            let year = now.year();
            let period = if now.month() <= 6 { "1" } else { "2" };
            let sem_id = Uuid::new_v4().to_string();
            conn.execute(
                r#"INSERT INTO semesters (id, owner_user_id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at)
                   VALUES (?1, 'default', ?2, ?3, ?4, 'America/Bogota', 5.0, 3.0, 1, ?5)"#,
                params![
                    sem_id,
                    format!("Semestre {year}-{period}"),
                    start.format("%Y-%m-%d").to_string(),
                    end.format("%Y-%m-%d").to_string(),
                    now.to_rfc3339()
                ],
            )?;
        }

        Ok(())
    }

    // -------------------------------------------------------------------------
    // Semesters
    // -------------------------------------------------------------------------

    pub fn get_active_semester(&self) -> AppResult<Semester> {
        let conn = self.lock()?;
        let found = conn
            .query_row(
                r#"SELECT id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at
                   FROM semesters WHERE owner_user_id = ?1 ORDER BY is_active DESC, created_at DESC LIMIT 1"#,
                params![self.user_id],
                row_to_semester,
            )
            .optional()?;
        if let Some(sem) = found {
            return Ok(sem);
        }
        // Automatically initialize a fresh semester for this user if none exist
        let now = Utc::now();
        let start = now.date_naive() - Duration::days(7);
        let end = start + Duration::days(126);
        let year = now.year();
        let period = if now.month() <= 6 { "1" } else { "2" };
        let sem_id = Uuid::new_v4().to_string();
        conn.execute(
            r#"INSERT INTO semesters (id, owner_user_id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, 'America/Bogota', 5.0, 3.0, 1, ?6)"#,
            params![
                sem_id,
                self.user_id,
                format!("Semestre {year}-{period}"),
                start.format("%Y-%m-%d").to_string(),
                end.format("%Y-%m-%d").to_string(),
                now.to_rfc3339()
            ],
        )?;
        conn.query_row(
            r#"SELECT id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at
               FROM semesters WHERE id = ?1"#,
            params![sem_id],
            row_to_semester,
        )
        .map_err(AppError::from)
    }

    pub fn list_semesters(&self) -> AppResult<Vec<Semester>> {
        let _ = self.get_active_semester()?;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at
               FROM semesters WHERE owner_user_id = ?1 ORDER BY is_active DESC, created_at DESC"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], row_to_semester)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_semester_summaries(&self) -> AppResult<Vec<SemesterSummary>> {
        let semesters = self.list_semesters()?;
        let mut out = Vec::with_capacity(semesters.len());
        for sem in semesters {
            let blocks = self.list_schedule_blocks(Some(&sem.id))?;
            let courses = self.list_courses(Some(&sem.id))?;
            let events = self.list_events(Some(&sem.id))?;
            let mut days_counts = [0usize; 7];
            let mut total_mins = 0i64;
            for b in &blocks {
                if (1..=7).contains(&b.day_of_week) {
                    days_counts[(b.day_of_week - 1) as usize] += 1;
                }
                if let (Some(s), Some(e)) = (
                    parse_hhmm_to_minutes(&b.start_time),
                    parse_hhmm_to_minutes(&b.end_time),
                ) {
                    total_mins += (e - s).max(0) as i64;
                }
            }
            let total_credits: f64 = courses.iter().map(|c| c.credits).sum();
            out.push(SemesterSummary {
                semester: sem,
                block_count: blocks.len(),
                course_count: courses.len(),
                event_count: events.len(),
                weekly_hours: ((total_mins as f64 / 60.0) * 10.0).round() / 10.0,
                total_credits: (total_credits * 10.0).round() / 10.0,
                days_counts,
            });
        }
        Ok(out)
    }

    pub fn create_semester(&self, req: CreateSemesterRequest) -> AppResult<Semester> {
        if req.name.trim().is_empty() {
            return Err(AppError::BadRequest("El nombre del semestre es obligatorio".into()));
        }
        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE semesters SET is_active = 0 WHERE owner_user_id = ?1",
            params![self.user_id],
        )?;
        conn.execute(
            r#"INSERT INTO semesters (id, owner_user_id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9)"#,
            params![
                id,
                self.user_id,
                req.name.trim(),
                req.start_date,
                req.end_date,
                req.timezone.unwrap_or_else(|| "America/Bogota".into()),
                req.grade_scale_max.unwrap_or(5.0),
                req.passing_grade.unwrap_or(3.0),
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at
               FROM semesters WHERE id = ?1"#,
            params![id],
            row_to_semester,
        )
        .map_err(AppError::from)
    }

    pub fn activate_semester(&self, id: &str) -> AppResult<Semester> {
        let conn = self.lock()?;
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM semesters WHERE id = ?1 AND owner_user_id = ?2",
                params![id, self.user_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(AppError::NotFound(format!("Semestre {id}")));
        }
        conn.execute(
            "UPDATE semesters SET is_active = 0 WHERE owner_user_id = ?1",
            params![self.user_id],
        )?;
        conn.execute(
            "UPDATE semesters SET is_active = 1 WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        conn.query_row(
            r#"SELECT id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at
               FROM semesters WHERE id = ?1"#,
            params![id],
            row_to_semester,
        )
        .map_err(AppError::from)
    }

    pub fn delete_semester(&self, id: &str) -> AppResult<Semester> {
        {
            let conn = self.lock()?;
            let affected = conn.execute(
                "DELETE FROM semesters WHERE id = ?1 AND owner_user_id = ?2",
                params![id, self.user_id],
            )?;
            if affected == 0 {
                return Err(AppError::NotFound(format!("Semestre {id}")));
            }
        }
        // Ensure another semester is active (or create a fresh empty one if it was the last)
        let next_active = self.get_active_semester()?;
        if !next_active.is_active {
            return self.activate_semester(&next_active.id);
        }
        Ok(next_active)
    }

    pub fn duplicate_semester(
        &self,
        source_id: &str,
        req: DuplicateSemesterRequest,
    ) -> AppResult<Semester> {
        let src_sem = self
            .list_semesters()?
            .into_iter()
            .find(|s| s.id == source_id)
            .ok_or_else(|| AppError::NotFound(format!("Semestre {source_id}")))?;
        let new_sem = self.create_semester(CreateSemesterRequest {
            name: req.name,
            start_date: req.start_date,
            end_date: req.end_date,
            timezone: Some(src_sem.timezone),
            grade_scale_max: Some(src_sem.grade_scale_max),
            passing_grade: Some(src_sem.passing_grade),
        })?;

        let mut course_id_map = std::collections::HashMap::new();
        if req.copy_courses.unwrap_or(true) {
            for c in self.list_courses(Some(source_id))? {
                let created = self.create_course(CreateCourseRequest {
                    semester_id: Some(new_sem.id.clone()),
                    code: Some(c.code),
                    name: c.name,
                    professor: Some(c.professor),
                    room: Some(c.room),
                    credits: Some(c.credits),
                    color: Some(c.color),
                    max_absences: Some(c.max_absences),
                    target_grade: Some(c.target_grade),
                    notes_summary: Some(c.notes_summary),
                })?;
                course_id_map.insert(c.id, created.id);
            }
        }

        if req.copy_schedule.unwrap_or(true) {
            for b in self.list_schedule_blocks(Some(source_id))? {
                let mapped_cid = b
                    .course_id
                    .as_ref()
                    .and_then(|old| course_id_map.get(old).cloned());
                let _ = self.create_schedule_block(CreateScheduleBlockRequest {
                    semester_id: Some(new_sem.id.clone()),
                    course_id: mapped_cid,
                    title: b.title,
                    course_code: Some(b.course_code),
                    day_of_week: b.day_of_week,
                    start_time: b.start_time,
                    end_time: b.end_time,
                    room: Some(b.room),
                    professor: Some(b.professor),
                    block_type: Some(b.block_type),
                    color: Some(b.color),
                    notes: Some(b.notes),
                });
            }
        }

        Ok(new_sem)
    }

    pub fn clear_semester_schedule(
        &self,
        semester_id: Option<&str>,
        include_courses: bool,
    ) -> AppResult<ClearScheduleResponse> {
        let sem_id = match semester_id {
            Some(s) => {
                // Verify ownership
                let owns = self.list_semesters()?.into_iter().any(|x| x.id == s);
                if !owns {
                    return Err(AppError::NotFound(format!("Semestre {s}")));
                }
                s.to_string()
            }
            None => self.get_active_semester()?.id,
        };
        let conn = self.lock()?;
        let deleted_blocks =
            conn.execute("DELETE FROM schedule_blocks WHERE semester_id = ?1", params![sem_id])?;
        let deleted_courses = if include_courses {
            conn.execute("DELETE FROM courses WHERE semester_id = ?1", params![sem_id])?
        } else {
            0
        };
        Ok(ClearScheduleResponse {
            semester_id: sem_id,
            deleted_blocks,
            deleted_courses,
        })
    }

    // -------------------------------------------------------------------------
    // Courses
    // -------------------------------------------------------------------------

    pub fn list_courses(&self, semester_id: Option<&str>) -> AppResult<Vec<Course>> {
        let sem_id = match semester_id {
            Some(s) => s.to_string(),
            None => self.get_active_semester()?.id,
        };
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, semester_id, code, name, professor, room, credits, color, absences, max_absences, target_grade, notes_summary, created_at
               FROM courses WHERE semester_id = ?1 ORDER BY name ASC"#,
        )?;
        let rows = stmt
            .query_map(params![sem_id], row_to_course)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_course(&self, req: CreateCourseRequest) -> AppResult<Course> {
        if req.name.trim().is_empty() {
            return Err(AppError::BadRequest("El nombre de la materia es obligatorio".into()));
        }
        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&req.name));
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO courses (id, semester_id, code, name, professor, room, credits, color, absences, max_absences, target_grade, notes_summary, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12)"#,
            params![
                id,
                sem_id,
                req.code.unwrap_or_default().trim(),
                req.name.trim(),
                req.professor.unwrap_or_default().trim(),
                req.room.unwrap_or_default().trim(),
                req.credits.unwrap_or(3.0),
                color,
                req.max_absences.unwrap_or(8),
                req.target_grade.unwrap_or(4.2),
                req.notes_summary.unwrap_or_default(),
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, semester_id, code, name, professor, room, credits, color, absences, max_absences, target_grade, notes_summary, created_at
               FROM courses WHERE id = ?1"#,
            params![id],
            row_to_course,
        )
        .map_err(AppError::from)
    }

    pub fn update_course(&self, id: &str, req: UpdateCourseRequest) -> AppResult<Course> {
        let conn = self.lock()?;
        let mut course: Course = conn
            .query_row(
                r#"SELECT id, semester_id, code, name, professor, room, credits, color, absences, max_absences, target_grade, notes_summary, created_at
                   FROM courses WHERE id = ?1"#,
                params![id],
                row_to_course,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Materia {id}")))?;

        if let Some(v) = req.code { course.code = v; }
        if let Some(v) = req.name { course.name = v; }
        if let Some(v) = req.professor { course.professor = v; }
        if let Some(v) = req.room { course.room = v; }
        if let Some(v) = req.credits { course.credits = v; }
        if let Some(v) = req.color { course.color = v; }
        if let Some(v) = req.absences { course.absences = v.max(0); }
        if let Some(v) = req.max_absences { course.max_absences = v.max(1); }
        if let Some(v) = req.target_grade { course.target_grade = v; }
        if let Some(v) = req.notes_summary { course.notes_summary = v; }

        conn.execute(
            r#"UPDATE courses
               SET code=?2, name=?3, professor=?4, room=?5, credits=?6, color=?7, absences=?8, max_absences=?9, target_grade=?10, notes_summary=?11
               WHERE id=?1"#,
            params![
                id,
                course.code,
                course.name,
                course.professor,
                course.room,
                course.credits,
                course.color,
                course.absences,
                course.max_absences,
                course.target_grade,
                course.notes_summary
            ],
        )?;
        Ok(course)
    }

    pub fn delete_course(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM courses WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Materia {id}")));
        }
        Ok(())
    }

    pub fn find_or_create_course_by_name(
        &self,
        semester_id: &str,
        name: &str,
        code: &str,
        professor: &str,
        room: &str,
        color: &str,
    ) -> AppResult<Course> {
        let existing = self.list_courses(Some(semester_id))?;
        let needle = normalize_key(name);
        if let Some(found) = existing
            .into_iter()
            .find(|c| normalize_key(&c.name) == needle || (!code.is_empty() && c.code.eq_ignore_ascii_case(code)))
        {
            return Ok(found);
        }
        self.create_course(CreateCourseRequest {
            semester_id: Some(semester_id.to_string()),
            code: Some(code.to_string()),
            name: name.to_string(),
            professor: Some(professor.to_string()),
            room: Some(room.to_string()),
            credits: Some(3.0),
            color: Some(if color.is_empty() {
                pick_course_color(name)
            } else {
                color.to_string()
            }),
            max_absences: Some(8),
            target_grade: Some(4.2),
            notes_summary: None,
        })
    }

    // -------------------------------------------------------------------------
    // Schedule Blocks
    // -------------------------------------------------------------------------

    pub fn list_schedule_blocks(&self, semester_id: Option<&str>) -> AppResult<Vec<ScheduleBlock>> {
        let sem_id = match semester_id {
            Some(s) => s.to_string(),
            None => self.get_active_semester()?.id,
        };
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at
               FROM schedule_blocks WHERE semester_id = ?1
               ORDER BY day_of_week ASC, start_time ASC"#,
        )?;
        let rows = stmt
            .query_map(params![sem_id], row_to_schedule_block)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_schedule_block(&self, req: CreateScheduleBlockRequest) -> AppResult<ScheduleBlock> {
        if !(1..=7).contains(&req.day_of_week) {
            return Err(AppError::BadRequest("day_of_week debe estar entre 1 (Lunes) y 7 (Domingo)".into()));
        }
        let s_min = parse_hhmm_to_minutes(&req.start_time)
            .ok_or_else(|| AppError::BadRequest(format!("Hora de inicio inválida: {}", req.start_time)))?;
        let e_min = parse_hhmm_to_minutes(&req.end_time)
            .ok_or_else(|| AppError::BadRequest(format!("Hora de fin inválida: {}", req.end_time)))?;
        if e_min <= s_min {
            return Err(AppError::BadRequest("La hora de fin debe ser posterior a la hora de inicio".into()));
        }
        if req.title.trim().is_empty() {
            return Err(AppError::BadRequest("El título de la clase es obligatorio".into()));
        }

        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };

        let course_code = req.course_code.unwrap_or_default().trim().to_string();
        let room = req.room.unwrap_or_default().trim().to_string();
        let professor = req.professor.unwrap_or_default().trim().to_string();
        let raw_color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&req.title));

        let course_id = match req.course_id {
            Some(cid) => Some(cid),
            None => {
                let c = self.find_or_create_course_by_name(
                    &sem_id,
                    req.title.trim(),
                    &course_code,
                    &professor,
                    &room,
                    &raw_color,
                )?;
                Some(c.id)
            }
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO schedule_blocks
               (id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
            params![
                id,
                sem_id,
                course_id,
                req.title.trim(),
                course_code,
                req.day_of_week as i32,
                req.start_time.trim(),
                req.end_time.trim(),
                room,
                professor,
                req.block_type.unwrap_or_else(|| "clase".into()),
                raw_color,
                req.notes.unwrap_or_default(),
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at
               FROM schedule_blocks WHERE id = ?1"#,
            params![id],
            row_to_schedule_block,
        )
        .map_err(AppError::from)
    }

    pub fn update_schedule_block(&self, id: &str, req: CreateScheduleBlockRequest) -> AppResult<ScheduleBlock> {
        let conn = self.lock()?;
        let exists: Option<String> = conn
            .query_row("SELECT id FROM schedule_blocks WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::NotFound(format!("Bloque de horario {id}")));
        }
        conn.execute(
            r#"UPDATE schedule_blocks
               SET title=?2, course_code=?3, day_of_week=?4, start_time=?5, end_time=?6, room=?7, professor=?8, block_type=?9, color=?10, notes=?11
               WHERE id=?1"#,
            params![
                id,
                req.title.trim(),
                req.course_code.unwrap_or_default().trim(),
                req.day_of_week as i32,
                req.start_time.trim(),
                req.end_time.trim(),
                req.room.unwrap_or_default().trim(),
                req.professor.unwrap_or_default().trim(),
                req.block_type.unwrap_or_else(|| "clase".into()),
                req.color.unwrap_or_else(|| pick_course_color(&req.title)),
                req.notes.unwrap_or_default()
            ],
        )?;
        conn.query_row(
            r#"SELECT id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at
               FROM schedule_blocks WHERE id = ?1"#,
            params![id],
            row_to_schedule_block,
        )
        .map_err(AppError::from)
    }

    pub fn delete_schedule_block(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM schedule_blocks WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Bloque de horario {id}")));
        }
        Ok(())
    }

    pub fn bulk_import_schedule(&self, req: BulkImportScheduleRequest) -> AppResult<Vec<ScheduleBlock>> {
        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };
        if req.replace_existing.unwrap_or(false) {
            let conn = self.lock()?;
            conn.execute("DELETE FROM schedule_blocks WHERE semester_id = ?1", params![sem_id])?;
        }
        let mut created = Vec::with_capacity(req.blocks.len());
        for mut b in req.blocks {
            b.semester_id = Some(sem_id.clone());
            if let Ok(block) = self.create_schedule_block(b) {
                created.push(block);
            }
        }
        Ok(created)
    }

    // -------------------------------------------------------------------------
    // Events & Voice Captures
    // -------------------------------------------------------------------------

    pub fn list_events(&self, semester_id: Option<&str>) -> AppResult<Vec<AcademicEvent>> {
        let sem_id = match semester_id {
            Some(s) => s.to_string(),
            None => self.get_active_semester()?.id,
        };
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, semester_id, course_id, title, course_name, category, event_date, start_time, end_time,
                      location, description, priority, recurrence_rule, reminder_minutes_json, weight_percent,
                      source, original_transcript, audio_url, completed, color, created_at
               FROM events WHERE semester_id = ?1
               ORDER BY event_date ASC, start_time ASC"#,
        )?;
        let rows = stmt
            .query_map(params![sem_id], row_to_event)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_event(&self, id: &str) -> AppResult<AcademicEvent> {
        let conn = self.lock()?;
        conn.query_row(
            r#"SELECT id, semester_id, course_id, title, course_name, category, event_date, start_time, end_time,
                      location, description, priority, recurrence_rule, reminder_minutes_json, weight_percent,
                      source, original_transcript, audio_url, completed, color, created_at
               FROM events WHERE id = ?1"#,
            params![id],
            row_to_event,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("Evento {id}")))
    }

    pub fn create_event(&self, req: CreateEventRequest) -> AppResult<AcademicEvent> {
        if req.title.trim().is_empty() {
            return Err(AppError::BadRequest("El título del evento es obligatorio".into()));
        }
        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let category = req.category.unwrap_or_else(|| "otro".into());
        let reminders = req.reminder_minutes.unwrap_or_else(|| match category.as_str() {
            "parcial" | "sustentacion" => vec![1440, 120, 30],
            "quiz" | "entrega" => vec![1440, 60],
            _ => vec![60, 15],
        });
        let reminders_json = serde_json::to_string(&reminders).unwrap_or_else(|_| "[60,15]".into());
        let color = req.color.filter(|c| !c.is_empty()).unwrap_or_else(|| {
            match category.as_str() {
                "parcial" | "quiz" => "#C84B31".into(),
                "entrega" | "sustentacion" => "#9A6B2F".into(),
                _ => "#1E4D6B".into(),
            }
        });

        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO events
               (id, semester_id, course_id, title, course_name, category, event_date, start_time, end_time,
                location, description, priority, recurrence_rule, reminder_minutes_json, weight_percent,
                source, original_transcript, audio_url, completed, color, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, 0, ?19, ?20)"#,
            params![
                id,
                sem_id,
                req.course_id,
                req.title.trim(),
                req.course_name.unwrap_or_default().trim(),
                category,
                req.event_date.trim(),
                req.start_time.trim(),
                req.end_time.trim(),
                req.location.unwrap_or_default().trim(),
                req.description.unwrap_or_default(),
                req.priority.unwrap_or_else(|| "media".into()),
                req.recurrence_rule,
                reminders_json,
                req.weight_percent,
                req.source.unwrap_or_else(|| "manual".into()),
                req.original_transcript,
                req.audio_url,
                color,
                now
            ],
        )?;
        drop(conn);
        self.get_event(&id)
    }

    pub fn update_event(&self, id: &str, req: UpdateEventRequest) -> AppResult<AcademicEvent> {
        let mut ev = self.get_event(id)?;
        if let Some(v) = req.title { ev.title = v; }
        if let Some(v) = req.course_id { ev.course_id = Some(v); }
        if let Some(v) = req.course_name { ev.course_name = v; }
        if let Some(v) = req.category { ev.category = v; }
        if let Some(v) = req.event_date { ev.event_date = v; }
        if let Some(v) = req.start_time { ev.start_time = v; }
        if let Some(v) = req.end_time { ev.end_time = v; }
        if let Some(v) = req.location { ev.location = v; }
        if let Some(v) = req.description { ev.description = v; }
        if let Some(v) = req.priority { ev.priority = v; }
        if let Some(v) = req.recurrence_rule { ev.recurrence_rule = Some(v); }
        if let Some(v) = req.reminder_minutes { ev.reminder_minutes = v; }
        if let Some(v) = req.weight_percent { ev.weight_percent = Some(v); }
        if let Some(v) = req.completed { ev.completed = v; }
        if let Some(v) = req.color { ev.color = v; }

        let reminders_json = serde_json::to_string(&ev.reminder_minutes).unwrap_or_else(|_| "[60,15]".into());
        let conn = self.lock()?;
        conn.execute(
            r#"UPDATE events
               SET title=?2, course_id=?3, course_name=?4, category=?5, event_date=?6, start_time=?7, end_time=?8,
                   location=?9, description=?10, priority=?11, recurrence_rule=?12, reminder_minutes_json=?13,
                   weight_percent=?14, completed=?15, color=?16
               WHERE id=?1"#,
            params![
                id,
                ev.title,
                ev.course_id,
                ev.course_name,
                ev.category,
                ev.event_date,
                ev.start_time,
                ev.end_time,
                ev.location,
                ev.description,
                ev.priority,
                ev.recurrence_rule,
                reminders_json,
                ev.weight_percent,
                ev.completed as i32,
                ev.color
            ],
        )?;
        Ok(ev)
    }

    pub fn delete_event(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM events WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Evento {id}")));
        }
        Ok(())
    }

    pub fn record_voice_capture(
        &self,
        transcript: &str,
        audio_filename: Option<String>,
        audio_url: Option<String>,
        duration_secs: Option<f64>,
        event_id: Option<String>,
        parsed_summary: &str,
        confidence: f32,
    ) -> AppResult<VoiceCapture> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO voice_captures
               (id, owner_user_id, transcript, audio_filename, audio_url, duration_secs, event_id, parsed_summary, confidence, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
            params![
                id,
                self.user_id,
                transcript,
                audio_filename,
                audio_url,
                duration_secs,
                event_id,
                parsed_summary,
                confidence,
                now
            ],
        )?;
        Ok(VoiceCapture {
            id,
            transcript: transcript.to_string(),
            audio_filename,
            audio_url,
            duration_secs,
            event_id,
            parsed_summary: parsed_summary.to_string(),
            confidence,
            created_at: now,
        })
    }

    pub fn list_voice_captures(&self) -> AppResult<Vec<VoiceCapture>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, transcript, audio_filename, audio_url, duration_secs, event_id, parsed_summary, confidence, created_at
               FROM voice_captures WHERE owner_user_id = ?1 ORDER BY created_at DESC LIMIT 40"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], |r| {
                Ok(VoiceCapture {
                    id: r.get(0)?,
                    transcript: r.get(1)?,
                    audio_filename: r.get(2)?,
                    audio_url: r.get(3)?,
                    duration_secs: r.get(4)?,
                    event_id: r.get(5)?,
                    parsed_summary: r.get(6)?,
                    confidence: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn detect_conflicts(
        &self,
        event_date: &str,
        start_time: &str,
        end_time: &str,
    ) -> AppResult<Vec<ConflictInfo>> {
        let mut conflicts = Vec::new();
        let Some(date) = NaiveDate::parse_from_str(event_date, "%Y-%m-%d").ok() else {
            return Ok(conflicts);
        };
        let Some(s_min) = parse_hhmm_to_minutes(start_time) else {
            return Ok(conflicts);
        };
        let Some(e_min) = parse_hhmm_to_minutes(end_time) else {
            return Ok(conflicts);
        };
        let weekday = date.weekday().number_from_monday() as u8;

        for block in self.list_schedule_blocks(None)? {
            if block.day_of_week == weekday {
                if let (Some(bs), Some(be)) = (
                    parse_hhmm_to_minutes(&block.start_time),
                    parse_hhmm_to_minutes(&block.end_time),
                ) {
                    if s_min < be && bs < e_min {
                        conflicts.push(ConflictInfo {
                            conflict_type: "schedule_block".into(),
                            title: block.title.clone(),
                            start_time: block.start_time.clone(),
                            end_time: block.end_time.clone(),
                            detail: format!(
                                "Cruce con clase habitual ({} {}–{}{})",
                                weekday_name_es(weekday),
                                block.start_time,
                                block.end_time,
                                if block.room.is_empty() {
                                    String::new()
                                } else {
                                    format!(", {}", block.room)
                                }
                            ),
                        });
                    }
                }
            }
        }

        for ev in self.list_events(None)? {
            if ev.event_date == event_date && !ev.completed {
                if let (Some(es), Some(ee)) = (
                    parse_hhmm_to_minutes(&ev.start_time),
                    parse_hhmm_to_minutes(&ev.end_time),
                ) {
                    if s_min < ee && es < e_min {
                        conflicts.push(ConflictInfo {
                            conflict_type: "event".into(),
                            title: ev.title.clone(),
                            start_time: ev.start_time.clone(),
                            end_time: ev.end_time.clone(),
                            detail: format!(
                                "Cruce con evento agendado ({}–{})",
                                ev.start_time, ev.end_time
                            ),
                        });
                    }
                }
            }
        }

        Ok(conflicts)
    }

    // -------------------------------------------------------------------------
    // Grades
    // -------------------------------------------------------------------------

    pub fn list_grade_items(&self) -> AppResult<Vec<GradeItem>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, course_id, name, weight_percent, score, max_score, due_date, notes, created_at
               FROM grade_items ORDER BY created_at ASC"#,
        )?;
        let rows = stmt
            .query_map([], row_to_grade_item)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_grade_item(&self, req: CreateGradeItemRequest) -> AppResult<GradeItem> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let sem = self.get_active_semester()?;
        let max_score = req.max_score.unwrap_or(sem.grade_scale_max);
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO grade_items (id, course_id, name, weight_percent, score, max_score, due_date, notes, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
            params![
                id,
                req.course_id,
                req.name.trim(),
                req.weight_percent.clamp(0.0, 100.0),
                req.score,
                max_score,
                req.due_date,
                req.notes.unwrap_or_default(),
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, course_id, name, weight_percent, score, max_score, due_date, notes, created_at
               FROM grade_items WHERE id = ?1"#,
            params![id],
            row_to_grade_item,
        )
        .map_err(AppError::from)
    }

    pub fn update_grade_item(&self, id: &str, req: UpdateGradeItemRequest) -> AppResult<GradeItem> {
        let conn = self.lock()?;
        let mut item: GradeItem = conn
            .query_row(
                r#"SELECT id, course_id, name, weight_percent, score, max_score, due_date, notes, created_at
                   FROM grade_items WHERE id = ?1"#,
                params![id],
                row_to_grade_item,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Nota {id}")))?;

        if let Some(v) = req.name { item.name = v; }
        if let Some(v) = req.weight_percent { item.weight_percent = v.clamp(0.0, 100.0); }
        if let Some(v) = req.score { item.score = v; }
        if let Some(v) = req.max_score { item.max_score = v; }
        if let Some(v) = req.due_date { item.due_date = Some(v); }
        if let Some(v) = req.notes { item.notes = v; }

        conn.execute(
            r#"UPDATE grade_items SET name=?2, weight_percent=?3, score=?4, max_score=?5, due_date=?6, notes=?7 WHERE id=?1"#,
            params![
                id,
                item.name,
                item.weight_percent,
                item.score,
                item.max_score,
                item.due_date,
                item.notes
            ],
        )?;
        Ok(item)
    }

    pub fn delete_grade_item(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM grade_items WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Nota {id}")));
        }
        Ok(())
    }

    pub fn get_academic_grades_overview(&self) -> AppResult<AcademicOverviewGrades> {
        let sem = self.get_active_semester()?;
        let courses = self.list_courses(Some(&sem.id))?;
        let items = self.list_grade_items()?;
        Ok(compute_academic_overview(
            courses,
            items,
            sem.grade_scale_max,
            sem.passing_grade,
        ))
    }

    // -------------------------------------------------------------------------
    // Tasks
    // -------------------------------------------------------------------------

    pub fn list_tasks(&self, semester_id: Option<&str>) -> AppResult<Vec<AcademicTask>> {
        let sem_id = match semester_id {
            Some(s) => s.to_string(),
            None => self.get_active_semester()?.id,
        };
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, semester_id, course_id, course_name, title, description, status, priority,
                      due_date, due_time, estimated_minutes, checklist_json, color, created_at
               FROM tasks WHERE semester_id = ?1
               ORDER BY CASE status WHEN 'todo' THEN 0 WHEN 'in_progress' THEN 1 ELSE 2 END,
                        COALESCE(due_date, '9999-12-31') ASC,
                        CASE priority WHEN 'alta' THEN 0 WHEN 'media' THEN 1 ELSE 2 END"#,
        )?;
        let rows = stmt
            .query_map(params![sem_id], row_to_task)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_task(&self, req: CreateTaskRequest) -> AppResult<AcademicTask> {
        if req.title.trim().is_empty() {
            return Err(AppError::BadRequest("El título de la tarea es obligatorio".into()));
        }
        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let checklist_json =
            serde_json::to_string(&req.checklist.unwrap_or_default()).unwrap_or_else(|_| "[]".into());
        let course_name = req.course_name.unwrap_or_default();
        let color = req
            .color
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| pick_course_color(if course_name.is_empty() { &req.title } else { &course_name }));

        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO tasks
               (id, semester_id, course_id, course_name, title, description, status, priority, due_date, due_time, estimated_minutes, checklist_json, color, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
            params![
                id,
                sem_id,
                req.course_id,
                course_name.trim(),
                req.title.trim(),
                req.description.unwrap_or_default(),
                req.status.unwrap_or_else(|| "todo".into()),
                req.priority.unwrap_or_else(|| "media".into()),
                req.due_date,
                req.due_time,
                req.estimated_minutes.unwrap_or(60),
                checklist_json,
                color,
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, semester_id, course_id, course_name, title, description, status, priority,
                      due_date, due_time, estimated_minutes, checklist_json, color, created_at
               FROM tasks WHERE id = ?1"#,
            params![id],
            row_to_task,
        )
        .map_err(AppError::from)
    }

    pub fn update_task(&self, id: &str, req: UpdateTaskRequest) -> AppResult<AcademicTask> {
        let conn = self.lock()?;
        let mut task: AcademicTask = conn
            .query_row(
                r#"SELECT id, semester_id, course_id, course_name, title, description, status, priority,
                          due_date, due_time, estimated_minutes, checklist_json, color, created_at
                   FROM tasks WHERE id = ?1"#,
                params![id],
                row_to_task,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Tarea {id}")))?;

        if let Some(v) = req.course_id { task.course_id = Some(v); }
        if let Some(v) = req.course_name { task.course_name = v; }
        if let Some(v) = req.title { task.title = v; }
        if let Some(v) = req.description { task.description = v; }
        if let Some(v) = req.status { task.status = v; }
        if let Some(v) = req.priority { task.priority = v; }
        if let Some(v) = req.due_date { task.due_date = if v.is_empty() { None } else { Some(v) }; }
        if let Some(v) = req.due_time { task.due_time = if v.is_empty() { None } else { Some(v) }; }
        if let Some(v) = req.estimated_minutes { task.estimated_minutes = v; }
        if let Some(v) = req.checklist { task.checklist = v; }
        if let Some(v) = req.color { task.color = v; }

        let checklist_json = serde_json::to_string(&task.checklist).unwrap_or_else(|_| "[]".into());
        conn.execute(
            r#"UPDATE tasks
               SET course_id=?2, course_name=?3, title=?4, description=?5, status=?6, priority=?7,
                   due_date=?8, due_time=?9, estimated_minutes=?10, checklist_json=?11, color=?12
               WHERE id=?1"#,
            params![
                id,
                task.course_id,
                task.course_name,
                task.title,
                task.description,
                task.status,
                task.priority,
                task.due_date,
                task.due_time,
                task.estimated_minutes,
                checklist_json,
                task.color
            ],
        )?;
        Ok(task)
    }

    pub fn delete_task(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Tarea {id}")));
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Study Sessions, Notes & Flashcards
    // -------------------------------------------------------------------------

    pub fn list_study_sessions(&self) -> AppResult<Vec<StudySession>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, course_id, course_name, mode, duration_minutes, notes, completed_at
               FROM study_sessions WHERE owner_user_id = ?1 ORDER BY completed_at DESC LIMIT 100"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], |r| {
                Ok(StudySession {
                    id: r.get(0)?,
                    course_id: r.get(1)?,
                    course_name: r.get(2)?,
                    mode: r.get(3)?,
                    duration_minutes: r.get(4)?,
                    notes: r.get(5)?,
                    completed_at: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_study_session(&self, req: CreateStudySessionRequest) -> AppResult<StudySession> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        let course_name = req.course_name.unwrap_or_else(|| "Estudio general".into());
        let mode = req.mode.unwrap_or_else(|| "pomodoro".into());
        conn.execute(
            r#"INSERT INTO study_sessions (id, owner_user_id, course_id, course_name, mode, duration_minutes, notes, completed_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
            params![
                id,
                self.user_id,
                req.course_id,
                course_name,
                mode,
                req.duration_minutes.max(1),
                req.notes.unwrap_or_default(),
                now
            ],
        )?;
        Ok(StudySession {
            id,
            course_id: req.course_id,
            course_name,
            mode,
            duration_minutes: req.duration_minutes.max(1),
            notes: String::new(),
            completed_at: now,
        })
    }

    pub fn list_notes(&self) -> AppResult<Vec<StudyNote>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, course_id, course_name, title, content, tags_json, pinned, updated_at
               FROM notes WHERE owner_user_id = ?1 ORDER BY pinned DESC, updated_at DESC"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], row_to_note)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_note(&self, req: UpsertNoteRequest) -> AppResult<StudyNote> {
        let id = req.id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&req.tags.unwrap_or_default()).unwrap_or_else(|_| "[]".into());
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO notes (id, owner_user_id, course_id, course_name, title, content, tags_json, pinned, updated_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
               ON CONFLICT(id) DO UPDATE SET
                   course_id=excluded.course_id,
                   course_name=excluded.course_name,
                   title=excluded.title,
                   content=excluded.content,
                   tags_json=excluded.tags_json,
                   pinned=excluded.pinned,
                   updated_at=excluded.updated_at"#,
            params![
                id,
                self.user_id,
                req.course_id,
                req.course_name.unwrap_or_else(|| "General".into()),
                req.title.trim(),
                req.content,
                tags_json,
                req.pinned.unwrap_or(false) as i32,
                now
            ],
        )?;
        conn.query_row(
            r#"SELECT id, course_id, course_name, title, content, tags_json, pinned, updated_at
               FROM notes WHERE id = ?1"#,
            params![id],
            row_to_note,
        )
        .map_err(AppError::from)
    }

    pub fn delete_note(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM notes WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        Ok(())
    }

    pub fn list_flashcards(&self) -> AppResult<Vec<Flashcard>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at
               FROM flashcards WHERE owner_user_id = ?1 ORDER BY next_review ASC, created_at DESC"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], row_to_flashcard)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_flashcard(&self, req: CreateFlashcardRequest) -> AppResult<Flashcard> {
        if req.front.trim().is_empty() || req.back.trim().is_empty() {
            return Err(AppError::BadRequest("Anverso y reverso son obligatorios".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let today = now.date_naive().format("%Y-%m-%d").to_string();
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO flashcards (id, owner_user_id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 2.5, 0, ?7, ?8)"#,
            params![
                id,
                self.user_id,
                req.course_id,
                req.course_name.unwrap_or_else(|| "General".into()),
                req.front.trim(),
                req.back.trim(),
                today,
                now.to_rfc3339()
            ],
        )?;
        conn.query_row(
            r#"SELECT id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at
               FROM flashcards WHERE id = ?1"#,
            params![id],
            row_to_flashcard,
        )
        .map_err(AppError::from)
    }

    pub fn review_flashcard(&self, id: &str, quality: u8) -> AppResult<Flashcard> {
        let conn = self.lock()?;
        let card: Flashcard = conn
            .query_row(
                r#"SELECT id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at
                   FROM flashcards WHERE id = ?1"#,
                params![id],
                row_to_flashcard,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Flashcard {id}")))?;

        let today = Utc::now().date_naive();
        let (reps, ef, interval, next_review) = apply_sm2_review(&card, quality, today);

        conn.execute(
            r#"UPDATE flashcards SET repetitions=?2, ease_factor=?3, interval_days=?4, next_review=?5 WHERE id=?1"#,
            params![id, reps, ef, interval, next_review],
        )?;

        conn.query_row(
            r#"SELECT id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at
               FROM flashcards WHERE id = ?1"#,
            params![id],
            row_to_flashcard,
        )
        .map_err(AppError::from)
    }

    pub fn delete_flashcard(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM flashcards WHERE id = ?1", params![id])?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Notification Prefs & Notifications
    // -------------------------------------------------------------------------

    pub fn get_notification_prefs(&self) -> AppResult<NotificationPreferences> {
        let conn = self.lock()?;
        let whisper_configured = std::env::var("OPENAI_API_KEY").map(|s| !s.is_empty()).unwrap_or(false);
        conn.query_row(
            r#"SELECT enabled, sound_enabled, class_lead_minutes_json, exam_lead_minutes_json,
                      task_lead_minutes_json, quiet_hours_start, quiet_hours_end, timezone, calendar_feed_token
               FROM notification_prefs WHERE id = 1"#,
            [],
            |r| {
                let c_json: String = r.get(2)?;
                let e_json: String = r.get(3)?;
                let t_json: String = r.get(4)?;
                Ok(NotificationPreferences {
                    enabled: r.get::<_, i32>(0)? != 0,
                    sound_enabled: r.get::<_, i32>(1)? != 0,
                    class_lead_minutes: serde_json::from_str(&c_json).unwrap_or_else(|_| vec![15, 5]),
                    exam_lead_minutes: serde_json::from_str(&e_json).unwrap_or_else(|_| vec![1440, 120, 30]),
                    task_lead_minutes: serde_json::from_str(&t_json).unwrap_or_else(|_| vec![1440, 120]),
                    quiet_hours_start: r.get(5)?,
                    quiet_hours_end: r.get(6)?,
                    timezone: r.get(7)?,
                    calendar_feed_token: r.get(8)?,
                    stt_provider: if whisper_configured {
                        "openai_whisper".into()
                    } else {
                        "browser".into()
                    },
                    whisper_api_configured: whisper_configured,
                })
            },
        )
        .map_err(AppError::from)
    }

    pub fn update_notification_prefs(
        &self,
        req: UpdateNotificationPrefsRequest,
    ) -> AppResult<NotificationPreferences> {
        let mut prefs = self.get_notification_prefs()?;
        if let Some(v) = req.enabled { prefs.enabled = v; }
        if let Some(v) = req.sound_enabled { prefs.sound_enabled = v; }
        if let Some(v) = req.class_lead_minutes { prefs.class_lead_minutes = v; }
        if let Some(v) = req.exam_lead_minutes { prefs.exam_lead_minutes = v; }
        if let Some(v) = req.task_lead_minutes { prefs.task_lead_minutes = v; }
        if let Some(v) = req.quiet_hours_start { prefs.quiet_hours_start = if v.is_empty() { None } else { Some(v) }; }
        if let Some(v) = req.quiet_hours_end { prefs.quiet_hours_end = if v.is_empty() { None } else { Some(v) }; }
        if let Some(v) = req.timezone { prefs.timezone = v; }

        let conn = self.lock()?;
        conn.execute(
            r#"UPDATE notification_prefs
               SET enabled=?1, sound_enabled=?2, class_lead_minutes_json=?3, exam_lead_minutes_json=?4,
                   task_lead_minutes_json=?5, quiet_hours_start=?6, quiet_hours_end=?7, timezone=?8
               WHERE id = 1"#,
            params![
                prefs.enabled as i32,
                prefs.sound_enabled as i32,
                serde_json::to_string(&prefs.class_lead_minutes).unwrap_or_else(|_| "[15,5]".into()),
                serde_json::to_string(&prefs.exam_lead_minutes).unwrap_or_else(|_| "[1440,120,30]".into()),
                serde_json::to_string(&prefs.task_lead_minutes).unwrap_or_else(|_| "[1440,120]".into()),
                prefs.quiet_hours_start,
                prefs.quiet_hours_end,
                prefs.timezone
            ],
        )?;
        drop(conn);
        self.get_notification_prefs()
    }

    pub fn insert_notification_if_new(
        &self,
        dedup_key: &str,
        kind: &str,
        title: &str,
        body: &str,
        scheduled_for: &str,
        lead_minutes: i32,
        reference_id: Option<&str>,
    ) -> AppResult<Option<NotificationItem>> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        let inserted = conn.execute(
            r#"INSERT OR IGNORE INTO notifications
               (id, owner_user_id, dedup_key, kind, title, body, scheduled_for, lead_minutes, reference_id, read, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10)"#,
            params![
                id,
                self.user_id,
                dedup_key,
                kind,
                title,
                body,
                scheduled_for,
                lead_minutes,
                reference_id,
                now
            ],
        )?;
        if inserted == 0 {
            return Ok(None);
        }
        Ok(Some(NotificationItem {
            id,
            kind: kind.to_string(),
            title: title.to_string(),
            body: body.to_string(),
            scheduled_for: scheduled_for.to_string(),
            lead_minutes,
            reference_id: reference_id.map(|s| s.to_string()),
            read: false,
            created_at: now,
        }))
    }

    pub fn list_notifications(&self) -> AppResult<Vec<NotificationItem>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, kind, title, body, scheduled_for, lead_minutes, reference_id, read, created_at
               FROM notifications WHERE owner_user_id = ?1 ORDER BY created_at DESC LIMIT 50"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], |r| {
                Ok(NotificationItem {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    title: r.get(2)?,
                    body: r.get(3)?,
                    scheduled_for: r.get(4)?,
                    lead_minutes: r.get(5)?,
                    reference_id: r.get(6)?,
                    read: r.get::<_, i32>(7)? != 0,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn mark_notifications_read(&self, id: Option<&str>) -> AppResult<()> {
        let conn = self.lock()?;
        match id {
            Some(nid) => {
                conn.execute(
                    "UPDATE notifications SET read = 1 WHERE id = ?1 AND owner_user_id = ?2",
                    params![nid, self.user_id],
                )?;
            }
            None => {
                conn.execute(
                    "UPDATE notifications SET read = 1 WHERE owner_user_id = ?1",
                    params![self.user_id],
                )?;
            }
        }
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Dashboard Snapshot
    // -------------------------------------------------------------------------

    pub fn get_dashboard_snapshot(&self) -> AppResult<DashboardSnapshot> {
        let semester = self.get_active_semester()?;
        let prefs = self.get_notification_prefs()?;
        let tz: Tz = prefs
            .timezone
            .parse()
            .or_else(|_| semester.timezone.parse())
            .unwrap_or(chrono_tz::America::Bogota);

        let now_utc = Utc::now();
        let local_now = now_utc.with_timezone(&tz);
        let local_date = local_now.date_naive();
        let local_date_str = local_date.format("%Y-%m-%d").to_string();
        let local_time_str = local_now.format("%H:%M").to_string();
        let now_minutes = (local_now.hour() * 60 + local_now.minute()) as i32;
        let weekday = local_date.weekday().number_from_monday() as u8;

        let blocks = self.list_schedule_blocks(Some(&semester.id))?;
        let mut today_classes: Vec<ScheduleBlock> = blocks
            .iter()
            .filter(|b| b.day_of_week == weekday)
            .cloned()
            .collect();
        today_classes.sort_by(|a, b| a.start_time.cmp(&b.start_time));

        let mut current_class = None;
        for b in &today_classes {
            if let (Some(s), Some(e)) = (
                parse_hhmm_to_minutes(&b.start_time),
                parse_hhmm_to_minutes(&b.end_time),
            ) {
                if now_minutes >= s && now_minutes < e {
                    current_class = Some(b.clone());
                    break;
                }
            }
        }

        // Find next class across the next 7 days
        let mut next_class: Option<NextClassInfo> = None;
        'outer: for day_offset in 0..=7_i64 {
            let check_day = ((weekday as i64 - 1 + day_offset) % 7 + 1) as u8;
            let mut day_blocks: Vec<&ScheduleBlock> = blocks
                .iter()
                .filter(|b| b.day_of_week == check_day)
                .collect();
            day_blocks.sort_by(|a, b| a.start_time.cmp(&b.start_time));

            for b in day_blocks {
                if let Some(s) = parse_hhmm_to_minutes(&b.start_time) {
                    let delta = day_offset * 1440 + (s - now_minutes) as i64;
                    if delta > 0 {
                        let day_label = match day_offset {
                            0 => "Hoy".into(),
                            1 => "Mañana".into(),
                            _ => weekday_name_es(check_day).into(),
                        };
                        next_class = Some(NextClassInfo {
                            block: b.clone(),
                            starts_in_minutes: delta,
                            is_today: day_offset == 0,
                            day_label,
                        });
                        break 'outer;
                    }
                }
            }
        }

        let weekly_class_hours: f64 = blocks
            .iter()
            .filter_map(|b| {
                let s = parse_hhmm_to_minutes(&b.start_time)?;
                let e = parse_hhmm_to_minutes(&b.end_time)?;
                Some((e - s).max(0) as f64 / 60.0)
            })
            .sum();

        let all_events = self.list_events(Some(&semester.id))?;
        let today_events: Vec<AcademicEvent> = all_events
            .iter()
            .filter(|e| e.event_date == local_date_str)
            .cloned()
            .collect();
        let horizon = (local_date + Duration::days(14)).format("%Y-%m-%d").to_string();
        let upcoming_events: Vec<AcademicEvent> = all_events
            .iter()
            .filter(|e| !e.completed && e.event_date >= local_date_str && e.event_date <= horizon)
            .take(8)
            .cloned()
            .collect();

        let all_tasks = self.list_tasks(Some(&semester.id))?;
        let pending_tasks: Vec<AcademicTask> = all_tasks
            .into_iter()
            .filter(|t| t.status != "done")
            .collect();
        let pending_tasks_count = pending_tasks.len();
        let urgent_tasks = pending_tasks.into_iter().take(5).collect();

        let cards = self.list_flashcards()?;
        let due_flashcards_count = cards
            .iter()
            .filter(|c| c.next_review <= local_date_str)
            .count();

        let week_ago = (now_utc - Duration::days(7)).to_rfc3339();
        let sessions = self.list_study_sessions()?;
        let mut weekly_study_minutes = 0;
        let mut by_course: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
        for s in sessions {
            if s.completed_at >= week_ago {
                weekly_study_minutes += s.duration_minutes;
                *by_course.entry(s.course_name).or_insert(0) += s.duration_minutes;
            }
        }
        let mut study_minutes_by_course: Vec<CourseStudyStat> = by_course
            .into_iter()
            .map(|(course_name, minutes)| CourseStudyStat { course_name, minutes })
            .collect();
        study_minutes_by_course.sort_by(|a, b| b.minutes.cmp(&a.minutes));

        let grades_overview = self.get_academic_grades_overview()?;
        let unread_notifications = self
            .list_notifications()?
            .into_iter()
            .filter(|n| !n.read)
            .count();

        Ok(DashboardSnapshot {
            semester,
            server_now_iso: now_utc.to_rfc3339(),
            local_date: local_date_str,
            local_time: local_time_str,
            local_weekday: weekday,
            local_weekday_name: weekday_name_es(weekday).into(),
            current_class,
            next_class,
            today_classes,
            today_events,
            upcoming_events,
            pending_tasks_count,
            urgent_tasks,
            due_flashcards_count,
            weekly_study_minutes,
            study_minutes_by_course,
            semester_gpa: grades_overview.semester_gpa,
            total_credits: grades_overview.total_credits,
            weekly_class_hours: (weekly_class_hours * 10.0).round() / 10.0,
            unread_notifications,
        })
    }

    // -------------------------------------------------------------------------
    // Realistic University Demo Seed & Backup/Restore
    // -------------------------------------------------------------------------

    pub fn seed_demo_semester(&self) -> AppResult<()> {
        let sem = self.get_active_semester()?;
        let tz: Tz = sem.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let today = Utc::now().with_timezone(&tz).date_naive();

        // Clear current semester items before seeding (scoped to current user)
        {
            let conn = self.lock()?;
            conn.execute("DELETE FROM schedule_blocks WHERE semester_id = ?1", params![sem.id])?;
            conn.execute("DELETE FROM events WHERE semester_id = ?1", params![sem.id])?;
            conn.execute("DELETE FROM tasks WHERE semester_id = ?1", params![sem.id])?;
            conn.execute("DELETE FROM courses WHERE semester_id = ?1", params![sem.id])?;
            conn.execute("DELETE FROM flashcards WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM notes WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM study_sessions WHERE owner_user_id = ?1", params![self.user_id])?;
        }

        let calc = self.create_course(CreateCourseRequest {
            semester_id: Some(sem.id.clone()),
            code: Some("MAT-1210".into()),
            name: "Cálculo Diferencial".into(),
            professor: Some("Dr. Andrés Felipe Mora".into()),
            room: Some("Edificio 67 · Salón 302".into()),
            credits: Some(4.0),
            color: Some("#1E4D6B".into()),
            max_absences: Some(10),
            target_grade: Some(4.3),
            notes_summary: Some("Límites, derivadas, optimización y teorema del valor medio.".into()),
        })?;

        let ed = self.create_course(CreateCourseRequest {
            semester_id: Some(sem.id.clone()),
            code: Some("ISIS-1221".into()),
            name: "Estructuras de Datos".into(),
            professor: Some("Ing. Laura Valentina Pardo".into()),
            room: Some("Edificio 51 · Lab 404".into()),
            credits: Some(3.0),
            color: Some("#2D6A4F".into()),
            max_absences: Some(8),
            target_grade: Some(4.5),
            notes_summary: Some("Árboles AVL, grafos, tablas hash, complejidad asintótica.".into()),
        })?;

        let fis = self.create_course(CreateCourseRequest {
            semester_id: Some(sem.id.clone()),
            code: Some("FIS-1102".into()),
            name: "Física Mecánica".into(),
            professor: Some("Dra. Carolina Mejía".into()),
            room: Some("Edificio 52 · Salón 205".into()),
            credits: Some(4.0),
            color: Some("#C84B31".into()),
            max_absences: Some(10),
            target_grade: Some(4.0),
            notes_summary: Some("Cinemática, leyes de Newton, conservación de energía y momento.".into()),
        })?;

        let alg = self.create_course(CreateCourseRequest {
            semester_id: Some(sem.id.clone()),
            code: Some("MAT-1150".into()),
            name: "Álgebra Lineal".into(),
            professor: Some("Prof. Sebastián Duarte".into()),
            room: Some("Edificio 67 · Salón 210".into()),
            credits: Some(3.0),
            color: Some("#9A6B2F".into()),
            max_absences: Some(8),
            target_grade: Some(4.2),
            notes_summary: Some("Espacios vectoriales, transformaciones lineales, valores propios.".into()),
        })?;

        let arq = self.create_course(CreateCourseRequest {
            semester_id: Some(sem.id.clone()),
            code: Some("ISIS-2104".into()),
            name: "Arquitectura de Computadores".into(),
            professor: Some("Ing. Ricardo Ospina".into()),
            room: Some("Edificio 51 · Salón 308".into()),
            credits: Some(3.0),
            color: Some("#7A3B5E".into()),
            max_absences: Some(8),
            target_grade: Some(4.4),
            notes_summary: Some("RISC-V, pipeline, jerarquía de caché y memoria virtual.".into()),
        })?;

        // Weekly timetable blocks
        let slots = vec![
            (&calc, 1, "07:00", "09:00", "clase", "Edificio 67 · Salón 302"),
            (&calc, 3, "07:00", "09:00", "clase", "Edificio 67 · Salón 302"),
            (&ed,   1, "10:00", "12:00", "clase", "Edificio 51 · Salón 301"),
            (&ed,   4, "14:00", "16:00", "laboratorio", "Edificio 51 · Lab 404"),
            (&fis,  2, "11:00", "13:00", "clase", "Edificio 52 · Salón 205"),
            (&fis,  4, "11:00", "13:00", "clase", "Edificio 52 · Salón 205"),
            (&fis,  5, "09:00", "11:00", "laboratorio", "Edificio 52 · Lab Física 2"),
            (&alg,  2, "14:00", "16:00", "clase", "Edificio 67 · Salón 210"),
            (&alg,  5, "14:00", "16:00", "tutoria", "Edificio 67 · Salón 210"),
            (&arq,  3, "10:00", "12:00", "clase", "Edificio 51 · Salón 308"),
            (&arq,  5, "11:00", "13:00", "clase", "Edificio 51 · Salón 308"),
        ];
        for (course, day, start, end, btype, room) in slots {
            self.create_schedule_block(CreateScheduleBlockRequest {
                semester_id: Some(sem.id.clone()),
                course_id: Some(course.id.clone()),
                title: course.name.clone(),
                course_code: Some(course.code.clone()),
                day_of_week: day,
                start_time: start.into(),
                end_time: end.into(),
                room: Some(room.into()),
                professor: Some(course.professor.clone()),
                block_type: Some(btype.into()),
                color: Some(course.color.clone()),
                notes: None,
            })?;
        }

        // Next Tuesday for realistic exam event
        let mut days_to_tue = (2_i64 - today.weekday().number_from_monday() as i64).rem_euclid(7);
        if days_to_tue == 0 {
            days_to_tue = 7;
        }
        let next_tue = (today + Duration::days(days_to_tue)).format("%Y-%m-%d").to_string();
        let in_4_days = (today + Duration::days(4)).format("%Y-%m-%d").to_string();
        let in_6_days = (today + Duration::days(6)).format("%Y-%m-%d").to_string();

        let demo_ev = self.create_event(CreateEventRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(calc.id.clone()),
            title: "Parcial de Cálculo Diferencial".into(),
            course_name: Some(calc.name.clone()),
            category: Some("parcial".into()),
            event_date: next_tue.clone(),
            start_time: "09:00".into(),
            end_time: "11:00".into(),
            location: Some("Edificio 67 · Salón 302".into()),
            description: Some("Temas: reglas de derivación, regla de la cadena y optimización.".into()),
            priority: Some("alta".into()),
            recurrence_rule: None,
            reminder_minutes: Some(vec![1440, 120, 30]),
            weight_percent: Some(25.0),
            source: Some("voice".into()),
            original_transcript: Some("El martes tengo un parcial de Cálculo Diferencial de 9 a 11 en el salón 302, vale 25%".into()),
            audio_url: None,
            color: Some("#C84B31".into()),
        })?;

        self.record_voice_capture(
            "El martes tengo un parcial de Cálculo Diferencial de 9 a 11 en el salón 302, vale 25%",
            None,
            None,
            Some(4.8),
            Some(demo_ev.id),
            &format!("Parcial de Cálculo Diferencial · {next_tue} · 09:00–11:00"),
            0.96,
        )?;

        self.create_event(CreateEventRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(ed.id.clone()),
            title: "Sustentación Proyecto Árboles AVL".into(),
            course_name: Some(ed.name.clone()),
            category: Some("sustentacion".into()),
            event_date: in_4_days.clone(),
            start_time: "14:00".into(),
            end_time: "15:30".into(),
            location: Some("Edificio 51 · Lab 404".into()),
            description: Some("Presentación de benchmarks de inserción y rotaciones en vivo.".into()),
            priority: Some("alta".into()),
            recurrence_rule: None,
            reminder_minutes: Some(vec![1440, 60]),
            weight_percent: Some(20.0),
            source: Some("manual".into()),
            original_transcript: None,
            audio_url: None,
            color: Some("#2D6A4F".into()),
        })?;

        self.create_event(CreateEventRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(fis.id.clone()),
            title: "Quiz de Dinámica y Leyes de Newton".into(),
            course_name: Some(fis.name.clone()),
            category: Some("quiz".into()),
            event_date: in_6_days.clone(),
            start_time: "11:00".into(),
            end_time: "12:00".into(),
            location: Some("Edificio 52 · Salón 205".into()),
            description: Some("Traer calculadora científica y formulario autorizado.".into()),
            priority: Some("media".into()),
            recurrence_rule: None,
            reminder_minutes: Some(vec![1440, 60]),
            weight_percent: Some(10.0),
            source: Some("manual".into()),
            original_transcript: None,
            audio_url: None,
            color: Some("#C84B31".into()),
        })?;

        // Realistic grades for GPA & "cuánto necesito" calculator
        let grade_seeds = vec![
            (&calc.id, "Parcial 1 (Límites)", 25.0, Some(3.8)),
            (&calc.id, "Talleres y Quizzes", 20.0, Some(4.5)),
            (&calc.id, "Parcial 2 (Derivadas)", 25.0, None),
            (&calc.id, "Examen Final", 30.0, None),
            (&ed.id, "Laboratorio 1 (Listas y Pilas)", 20.0, Some(4.7)),
            (&ed.id, "Parcial 1", 25.0, Some(4.3)),
            (&ed.id, "Proyecto Árboles AVL", 25.0, None),
            (&ed.id, "Examen Final", 30.0, None),
            (&fis.id, "Parcial 1 (Cinemática)", 30.0, Some(2.9)),
            (&fis.id, "Informes de Laboratorio", 20.0, Some(4.2)),
            (&fis.id, "Parcial 2 (Dinámica)", 25.0, None),
            (&fis.id, "Examen Final", 25.0, None),
            (&alg.id, "Corte 1 (Matrices)", 30.0, Some(4.1)),
            (&alg.id, "Talleres", 20.0, Some(4.4)),
            (&alg.id, "Corte 2", 25.0, None),
            (&alg.id, "Final", 25.0, None),
            (&arq.id, "Laboratorio RISC-V", 30.0, Some(4.6)),
            (&arq.id, "Parcial 1", 30.0, Some(4.2)),
            (&arq.id, "Proyecto Pipeline", 40.0, None),
        ];
        for (cid, name, weight, score) in grade_seeds {
            self.create_grade_item(CreateGradeItemRequest {
                course_id: cid.clone(),
                name: name.into(),
                weight_percent: weight,
                score,
                max_score: Some(5.0),
                due_date: None,
                notes: None,
            })?;
        }

        // Academic tasks
        self.create_task(CreateTaskRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(calc.id.clone()),
            course_name: Some(calc.name.clone()),
            title: "Resolver taller de optimización y regla de L'Hôpital".into(),
            description: Some("Ejercicios impares de la sección 4.7 del Stewart.".into()),
            status: Some("in_progress".into()),
            priority: Some("alta".into()),
            due_date: Some(next_tue),
            due_time: Some("08:30".into()),
            estimated_minutes: Some(90),
            checklist: Some(vec![
                ChecklistItem { id: "1".into(), text: "Ejercicios 1 al 15 (máximos locales)".into(), done: true },
                ChecklistItem { id: "2".into(), text: "Ejercicios 17 al 29 (optimización aplicada)".into(), done: false },
                ChecklistItem { id: "3".into(), text: "Repasar errores del parcial 1".into(), done: false },
            ]),
            color: Some(calc.color.clone()),
        })?;

        self.create_task(CreateTaskRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(ed.id.clone()),
            course_name: Some(ed.name.clone()),
            title: "Implementar rotaciones dobles LR/RL en árbol AVL".into(),
            description: Some("Agregar pruebas unitarias y gráficas de tiempo de ejecución.".into()),
            status: Some("todo".into()),
            priority: Some("alta".into()),
            due_date: Some(in_4_days),
            due_time: Some("12:00".into()),
            estimated_minutes: Some(120),
            checklist: Some(vec![
                ChecklistItem { id: "1".into(), text: "Factor de equilibrio en cada nodo".into(), done: true },
                ChecklistItem { id: "2".into(), text: "Rotaciones izquierda-derecha y derecha-izquierda".into(), done: false },
            ]),
            color: Some(ed.color.clone()),
        })?;

        self.create_task(CreateTaskRequest {
            semester_id: Some(sem.id.clone()),
            course_id: Some(fis.id.clone()),
            course_name: Some(fis.name.clone()),
            title: "Informe de laboratorio: plano inclinado y fricción".into(),
            description: Some("Incluir propagación de incertidumbres y regresión lineal.".into()),
            status: Some("todo".into()),
            priority: Some("media".into()),
            due_date: Some(in_6_days),
            due_time: Some("23:59".into()),
            estimated_minutes: Some(75),
            checklist: None,
            color: Some(fis.color.clone()),
        })?;

        // Study notes & SM-2 flashcards
        self.upsert_note(UpsertNoteRequest {
            id: None,
            course_id: Some(calc.id.clone()),
            course_name: Some(calc.name.clone()),
            title: "Resumen clave para Parcial 2: Reglas de Derivación".into(),
            content: "## Regla de la Cadena\nSi y = f(g(x)), entonces dy/dx = f'(g(x)) · g'(x).\n\n## Optimización\n1. Identificar función objetivo y restricción.\n2. Hallar puntos críticos donde f'(x) = 0 o no existe.\n3. Verificar con el criterio de la segunda derivada (f''(c) > 0 mínimo, f''(c) < 0 máximo).\n\n## Derivadas frecuentes\n- d/dx [ln(x)] = 1/x\n- d/dx [e^x] = e^x\n- d/dx [arctan(x)] = 1 / (1 + x²)".into(),
            tags: Some(vec!["parcial".into(), "derivadas".into(), "fórmulas".into()]),
            pinned: Some(true),
        })?;

        self.upsert_note(UpsertNoteRequest {
            id: None,
            course_id: Some(ed.id.clone()),
            course_name: Some(ed.name.clone()),
            title: "Complejidad de Estructuras de Datos".into(),
            content: "## Resumen Big-O\n- Árbol AVL: búsqueda, inserción y borrado O(log n) garantizado.\n- Tabla Hash: promedio O(1), peor caso O(n).\n- Dijkstra con Heap Binario: O((V + E) log V).".into(),
            tags: Some(vec!["complejidad".into(), "avl".into()]),
            pinned: Some(false),
        })?;

        let card_seeds = vec![
            (&calc, "¿Cuál es la derivada de f(x) = ln(g(x))?", "f'(x) = g'(x) / g(x)  (por regla de la cadena)"),
            (&calc, "¿Qué establece el Teorema del Valor Medio (TVM)?", "Si f es continua en [a,b] y derivable en (a,b), existe c en (a,b) tal que f'(c) = (f(b) - f(a)) / (b - a)."),
            (&ed, "¿Cuál es la invariante de altura en un árbol AVL?", "Para todo nodo, el factor de equilibrio |altura(izq) - altura(der)| <= 1."),
            (&fis, "¿Cuándo se conserva la energía mecánica total?", "Cuando solo actúan fuerzas conservativas (como la gravedad o resortes ideales) y el trabajo de fuerzas no conservativas es cero."),
        ];
        for (c, front, back) in card_seeds {
            self.create_flashcard(CreateFlashcardRequest {
                course_id: Some(c.id.clone()),
                course_name: Some(c.name.clone()),
                front: front.into(),
                back: back.into(),
            })?;
        }

        // A couple of completed focus sessions for weekly stats
        self.create_study_session(CreateStudySessionRequest {
            course_id: Some(calc.id.clone()),
            course_name: Some(calc.name.clone()),
            mode: Some("pomodoro".into()),
            duration_minutes: 50,
            notes: Some("Práctica de optimización".into()),
        })?;
        self.create_study_session(CreateStudySessionRequest {
            course_id: Some(ed.id.clone()),
            course_name: Some(ed.name.clone()),
            mode: Some("deep_work".into()),
            duration_minutes: 75,
            notes: Some("Implementación árbol AVL".into()),
        })?;

        self.seed_demo_social()?;

        Ok(())
    }

    pub fn export_full_backup(&self) -> AppResult<FullBackupPayload> {
        let sem = self.get_active_semester()?;
        Ok(FullBackupPayload {
            exported_at: Utc::now().to_rfc3339(),
            version: env!("CARGO_PKG_VERSION").into(),
            semesters: self.list_semesters()?,
            courses: self.list_courses(Some(&sem.id))?,
            schedule_blocks: self.list_schedule_blocks(Some(&sem.id))?,
            events: self.list_events(Some(&sem.id))?,
            grade_items: self.list_grade_items()?,
            tasks: self.list_tasks(Some(&sem.id))?,
            study_sessions: self.list_study_sessions()?,
            notes: self.list_notes()?,
            flashcards: self.list_flashcards()?,
            profile: self.get_profile().ok(),
            friends: self.list_friends().unwrap_or_default(),
            study_groups: self.list_study_groups().unwrap_or_default(),
        })
    }
}

fn row_to_semester(r: &rusqlite::Row<'_>) -> rusqlite::Result<Semester> {
    Ok(Semester {
        id: r.get(0)?,
        name: r.get(1)?,
        start_date: r.get(2)?,
        end_date: r.get(3)?,
        timezone: r.get(4)?,
        grade_scale_max: r.get(5)?,
        passing_grade: r.get(6)?,
        is_active: r.get::<_, i32>(7)? != 0,
        created_at: r.get(8)?,
    })
}

fn row_to_course(r: &rusqlite::Row<'_>) -> rusqlite::Result<Course> {
    Ok(Course {
        id: r.get(0)?,
        semester_id: r.get(1)?,
        code: r.get(2)?,
        name: r.get(3)?,
        professor: r.get(4)?,
        room: r.get(5)?,
        credits: r.get(6)?,
        color: r.get(7)?,
        absences: r.get(8)?,
        max_absences: r.get(9)?,
        target_grade: r.get(10)?,
        notes_summary: r.get(11)?,
        created_at: r.get(12)?,
    })
}

fn row_to_schedule_block(r: &rusqlite::Row<'_>) -> rusqlite::Result<ScheduleBlock> {
    Ok(ScheduleBlock {
        id: r.get(0)?,
        semester_id: r.get(1)?,
        course_id: r.get(2)?,
        title: r.get(3)?,
        course_code: r.get(4)?,
        day_of_week: r.get::<_, i32>(5)? as u8,
        start_time: r.get(6)?,
        end_time: r.get(7)?,
        room: r.get(8)?,
        professor: r.get(9)?,
        block_type: r.get(10)?,
        color: r.get(11)?,
        notes: r.get(12)?,
        created_at: r.get(13)?,
    })
}

fn row_to_event(r: &rusqlite::Row<'_>) -> rusqlite::Result<AcademicEvent> {
    let rem_json: String = r.get(13)?;
    Ok(AcademicEvent {
        id: r.get(0)?,
        semester_id: r.get(1)?,
        course_id: r.get(2)?,
        title: r.get(3)?,
        course_name: r.get(4)?,
        category: r.get(5)?,
        event_date: r.get(6)?,
        start_time: r.get(7)?,
        end_time: r.get(8)?,
        location: r.get(9)?,
        description: r.get(10)?,
        priority: r.get(11)?,
        recurrence_rule: r.get(12)?,
        reminder_minutes: serde_json::from_str(&rem_json).unwrap_or_else(|_| vec![60, 15]),
        weight_percent: r.get(14)?,
        source: r.get(15)?,
        original_transcript: r.get(16)?,
        audio_url: r.get(17)?,
        completed: r.get::<_, i32>(18)? != 0,
        color: r.get(19)?,
        created_at: r.get(20)?,
    })
}

fn row_to_grade_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<GradeItem> {
    Ok(GradeItem {
        id: r.get(0)?,
        course_id: r.get(1)?,
        name: r.get(2)?,
        weight_percent: r.get(3)?,
        score: r.get(4)?,
        max_score: r.get(5)?,
        due_date: r.get(6)?,
        notes: r.get(7)?,
        created_at: r.get(8)?,
    })
}

fn row_to_task(r: &rusqlite::Row<'_>) -> rusqlite::Result<AcademicTask> {
    let cl_json: String = r.get(11)?;
    Ok(AcademicTask {
        id: r.get(0)?,
        semester_id: r.get(1)?,
        course_id: r.get(2)?,
        course_name: r.get(3)?,
        title: r.get(4)?,
        description: r.get(5)?,
        status: r.get(6)?,
        priority: r.get(7)?,
        due_date: r.get(8)?,
        due_time: r.get(9)?,
        estimated_minutes: r.get(10)?,
        checklist: serde_json::from_str::<Vec<ChecklistItem>>(&cl_json).unwrap_or_default(),
        color: r.get(12)?,
        created_at: r.get(13)?,
    })
}

fn row_to_note(r: &rusqlite::Row<'_>) -> rusqlite::Result<StudyNote> {
    let tags_json: String = r.get(5)?;
    Ok(StudyNote {
        id: r.get(0)?,
        course_id: r.get(1)?,
        course_name: r.get(2)?,
        title: r.get(3)?,
        content: r.get(4)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        pinned: r.get::<_, i32>(6)? != 0,
        updated_at: r.get(7)?,
    })
}

fn row_to_flashcard(r: &rusqlite::Row<'_>) -> rusqlite::Result<Flashcard> {
    Ok(Flashcard {
        id: r.get(0)?,
        course_id: r.get(1)?,
        course_name: r.get(2)?,
        front: r.get(3)?,
        back: r.get(4)?,
        repetitions: r.get(5)?,
        ease_factor: r.get(6)?,
        interval_days: r.get(7)?,
        next_review: r.get(8)?,
        created_at: r.get(9)?,
    })
}

pub fn normalize_key(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn generate_token(len: usize) -> String {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

fn ensure_column(conn: &Connection, table: &str, col: &str, col_def: &str) -> AppResult<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !cols.iter().any(|c| c == col) {
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {col} {col_def}"),
            [],
        )?;
    }
    Ok(())
}
