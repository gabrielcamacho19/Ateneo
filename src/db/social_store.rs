use chrono::{Datelike, Duration, Timelike, Utc};
use chrono_tz::Tz;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    pick_course_color, AcademicAnalytics, AddRoomGoalRequest, BackupRestoreSummary,
    CreateDeliverableRequest, CreateFlashcardRequest, CreateFriendBlockRequest,
    CreateFriendRequest, CreateStudyGroupRequest, CreateStudyRoomRequest, Friend,
    FriendScheduleBlock, FriendShareBlock, FriendSharePayload, FullBackupPayload,
    GroupDeliverable, LeaderboardEntry, PostRoomMessageRequest, RoomGoal, RoomJoinRequest,
    RoomMessage, RoomParticipant, SocialMatchResponse, SocialOverview, StudentProfile,
    StudyGroup, StudyPackCard, StudyPackNote, StudyPackPayload, StudyRoom, UpdateDeliverableRequest,
    UpdateFriendRequest, UpdateProfileRequest, UpsertNoteRequest,
};
use crate::social::{compute_social_match, is_friend_free_at};
use crate::study::compute_academic_analytics;

use super::{generate_token, Database};

impl Database {
    // -------------------------------------------------------------------------
    // Student Profile
    // -------------------------------------------------------------------------

    pub fn get_profile(&self) -> AppResult<StudentProfile> {
        let conn = self.lock()?;
        let found: Option<StudentProfile> = conn
            .query_row(
                r#"SELECT p.name, p.friend_code, p.university, p.major, p.avatar_color, p.status,
                          p.status_message, p.weekly_goal_minutes, p.schedule_visibility, u.username
                   FROM user_profiles p
                   LEFT JOIN users u ON u.id = p.user_id
                   WHERE p.user_id = ?1"#,
                params![self.user_id],
                |r| {
                    Ok(StudentProfile {
                        name: r.get(0)?,
                        friend_code: r.get(1)?,
                        university: r.get(2)?,
                        major: r.get(3)?,
                        avatar_color: r.get(4)?,
                        status: r.get(5)?,
                        status_message: r.get(6)?,
                        weekly_goal_minutes: r.get(7)?,
                        schedule_visibility: r.get(8)?,
                        username: r.get(9)?,
                    })
                },
            )
            .optional()?;
        if let Some(p) = found {
            return Ok(p);
        }
        let fcode = format!("ATENEO-{}", generate_token(4).to_uppercase());
        conn.execute(
            "INSERT INTO user_profiles (user_id, friend_code) VALUES (?1, ?2)",
            params![self.user_id, fcode],
        )?;
        Ok(StudentProfile {
            name: "Estudiante Ateneo".into(),
            friend_code: fcode,
            university: "Universidad".into(),
            major: "Ingeniería de Sistemas".into(),
            avatar_color: "#1E4D6B".into(),
            status: "disponible".into(),
            status_message: "Enfocado en el semestre".into(),
            weekly_goal_minutes: 300,
            schedule_visibility: "friends".into(),
            username: None,
        })
    }

    pub fn update_profile(&self, req: UpdateProfileRequest) -> AppResult<StudentProfile> {
        let mut prof = self.get_profile()?;
        if let Some(v) = req.name {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                prof.name = trimmed.to_string();
            }
        }
        if let Some(v) = req.university {
            prof.university = v.trim().to_string();
        }
        if let Some(v) = req.major {
            prof.major = v.trim().to_string();
        }
        if let Some(v) = req.avatar_color {
            if !v.trim().is_empty() {
                prof.avatar_color = v.trim().to_string();
            }
        }
        if let Some(v) = req.status {
            prof.status = v.trim().to_string();
        }
        if let Some(v) = req.status_message {
            prof.status_message = v.trim().to_string();
        }
        if let Some(v) = req.weekly_goal_minutes {
            prof.weekly_goal_minutes = v.clamp(60, 4200);
        }
        if let Some(v) = req.schedule_visibility {
            if matches!(v.as_str(), "friends" | "busy_only" | "private") {
                prof.schedule_visibility = v;
            }
        }

        let conn = self.lock()?;
        conn.execute(
            r#"UPDATE user_profiles
               SET name=?1, university=?2, major=?3, avatar_color=?4, status=?5, status_message=?6,
                   weekly_goal_minutes=?7, schedule_visibility=?8
               WHERE user_id = ?9"#,
            params![
                prof.name,
                prof.university,
                prof.major,
                prof.avatar_color,
                prof.status,
                prof.status_message,
                prof.weekly_goal_minutes,
                prof.schedule_visibility,
                self.user_id
            ],
        )?;
        if self.user_id == "default" {
            let _ = conn.execute(
                r#"UPDATE student_profile
                   SET name=?1, university=?2, major=?3, avatar_color=?4, status=?5, status_message=?6,
                       weekly_goal_minutes=?7, schedule_visibility=?8
                   WHERE id = 1"#,
                params![
                    prof.name,
                    prof.university,
                    prof.major,
                    prof.avatar_color,
                    prof.status,
                    prof.status_message,
                    prof.weekly_goal_minutes,
                    prof.schedule_visibility
                ],
            );
        } else {
            let _ = conn.execute(
                r#"UPDATE users
                   SET display_name=?1, university=?2, major=?3, avatar_color=?4, schedule_visibility=?5
                   WHERE id = ?6"#,
                params![
                    prof.name,
                    prof.university,
                    prof.major,
                    prof.avatar_color,
                    prof.schedule_visibility,
                    self.user_id
                ],
            );
        }
        Ok(prof)
    }

    pub fn build_my_share_payload(&self) -> AppResult<FriendSharePayload> {
        let profile = self.get_profile()?;
        let blocks = self.list_schedule_blocks(None)?;
        let analytics = self.get_academic_analytics()?;
        let share_blocks = blocks
            .into_iter()
            .map(|b| FriendShareBlock {
                title: b.title,
                course_code: b.course_code,
                day_of_week: b.day_of_week,
                start_time: b.start_time,
                end_time: b.end_time,
                room: b.room,
                color: b.color,
            })
            .collect();

        Ok(FriendSharePayload {
            version: 1,
            name: profile.name,
            friend_code: profile.friend_code,
            university: profile.university,
            major: profile.major,
            avatar_color: profile.avatar_color,
            status: profile.status,
            status_message: profile.status_message,
            weekly_study_minutes: analytics.weekly_study_minutes,
            streak_days: analytics.current_streak_days,
            blocks: share_blocks,
        })
    }

    // -------------------------------------------------------------------------
    // Friends & Friend Schedules
    // -------------------------------------------------------------------------

    pub fn list_friends(&self) -> AppResult<Vec<Friend>> {
        let (mut friends, all_blocks) = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(
                r#"SELECT f.id, f.name, f.friend_code, f.university, f.major, f.avatar_color, f.status, f.status_message,
                          f.weekly_study_minutes, f.streak_days, f.is_favorite, f.notes, f.created_at,
                          f.linked_user_id, u.username, COALESCE(p.schedule_visibility, 'friends')
                   FROM friends f
                   LEFT JOIN users u ON u.id = f.linked_user_id
                   LEFT JOIN user_profiles p ON p.user_id = f.linked_user_id
                   WHERE f.owner_user_id = ?1
                   ORDER BY f.is_favorite DESC, f.name ASC"#,
            )?;
            let friends: Vec<Friend> = stmt
                .query_map(params![self.user_id], |r| {
                    Ok(Friend {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        friend_code: r.get(2)?,
                        university: r.get(3)?,
                        major: r.get(4)?,
                        avatar_color: r.get(5)?,
                        status: r.get(6)?,
                        status_message: r.get(7)?,
                        weekly_study_minutes: r.get(8)?,
                        streak_days: r.get(9)?,
                        is_favorite: r.get::<_, i32>(10)? != 0,
                        notes: r.get(11)?,
                        linked_user_id: r.get(13)?,
                        linked_username: r.get(14)?,
                        schedule_visibility: r.get(15)?,
                        level: 1,
                        pet_id: "gato".to_string(),
                        equipped_frame: "none".to_string(),
                        equipped_title: "none".to_string(),
                        blocks: Vec::new(),
                        created_at: r.get(12)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut bstmt = conn.prepare(
                r#"SELECT id, friend_id, title, course_code, day_of_week, start_time, end_time, room, color
                   FROM friend_blocks ORDER BY day_of_week ASC, start_time ASC"#,
            )?;
            let all_blocks: Vec<FriendScheduleBlock> = bstmt
                .query_map([], |r| {
                    Ok(FriendScheduleBlock {
                        id: r.get(0)?,
                        friend_id: r.get(1)?,
                        title: r.get(2)?,
                        course_code: r.get(3)?,
                        day_of_week: r.get::<_, i32>(4)? as u8,
                        start_time: r.get(5)?,
                        end_time: r.get(6)?,
                        room: r.get(7)?,
                        color: r.get(8)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            (friends, all_blocks)
        };

        for f in &mut friends {
            if let Some(ref linked_uid) = f.linked_user_id {
                // Live-sync schedule, profile & visibility from the linked registered Ateneo account!
                let other_db = self.for_user(linked_uid.clone());
                if let Ok(other_prof) = other_db.get_profile() {
                    f.name = other_prof.name;
                    f.university = other_prof.university;
                    f.major = other_prof.major;
                    f.avatar_color = other_prof.avatar_color;
                    f.status = other_prof.status;
                    f.status_message = other_prof.status_message;
                    f.schedule_visibility = other_prof.schedule_visibility.clone();
                    if let Ok(other_analytics) = other_db.get_academic_analytics() {
                        f.weekly_study_minutes = other_analytics.weekly_study_minutes;
                        f.streak_days = other_analytics.current_streak_days;
                    }
                    let (lvl, g_streak, pet, frame, title) = other_db.get_gamification_badge();
                    f.level = lvl;
                    f.streak_days = f.streak_days.max(g_streak);
                    f.pet_id = pet;
                    f.equipped_frame = frame;
                    f.equipped_title = title;
                    if other_prof.schedule_visibility == "private" {
                        f.blocks = Vec::new();
                    } else if let Ok(live_blocks) = other_db.list_schedule_blocks(None) {
                        let busy_only = other_prof.schedule_visibility == "busy_only";
                        f.blocks = live_blocks
                            .into_iter()
                            .map(|b| FriendScheduleBlock {
                                id: b.id,
                                friend_id: f.id.clone(),
                                title: if busy_only { "Ocupado".into() } else { b.title },
                                course_code: if busy_only { String::new() } else { b.course_code },
                                day_of_week: b.day_of_week,
                                start_time: b.start_time,
                                end_time: b.end_time,
                                room: if busy_only { String::new() } else { b.room },
                                color: if busy_only { "#847E73".into() } else { b.color },
                            })
                            .collect();
                    }
                    continue;
                }
            }
            f.blocks = all_blocks
                .iter()
                .filter(|b| b.friend_id == f.id)
                .cloned()
                .collect();
            // Give unlinked/demo friends charming deterministic Lofi level, pet & frame
            let pets = ["gato", "buho", "zorro", "capybara", "plantita"];
            let frames = ["none", "sunset", "botanical", "lavender", "amber_glow"];
            let seed: usize = f.name.bytes().map(|b| b as usize).sum();
            f.level = (1 + (f.weekly_study_minutes / 55) + (f.streak_days / 3)).clamp(1, 15);
            f.pet_id = pets[seed % pets.len()].to_string();
            f.equipped_frame = frames[seed % frames.len()].to_string();
        }
        Ok(friends)
    }

    pub fn get_friend(&self, id: &str) -> AppResult<Friend> {
        let friends = self.list_friends()?;
        friends
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Amigo {id}")))
    }

    pub fn create_friend(&self, req: CreateFriendRequest) -> AppResult<Friend> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::BadRequest("El nombre del amigo es obligatorio".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let code = req
            .friend_code
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| format!("ATENEO-{}", generate_token(4).to_uppercase()));
        let color = req
            .avatar_color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&name));

        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO friends
                   (id, owner_user_id, name, friend_code, university, major, avatar_color, status, status_message,
                    weekly_study_minutes, streak_days, is_favorite, notes, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
                params![
                    id,
                    self.user_id,
                    name,
                    code,
                    req.university.unwrap_or_default().trim(),
                    req.major.unwrap_or_default().trim(),
                    color,
                    req.status.unwrap_or_else(|| "disponible".into()),
                    req.status_message.unwrap_or_default().trim(),
                    req.weekly_study_minutes.unwrap_or(0).max(0),
                    req.streak_days.unwrap_or(0).max(0),
                    req.is_favorite.unwrap_or(false) as i32,
                    req.notes.unwrap_or_default().trim(),
                    now
                ],
            )?;

            if let Some(blocks) = req.blocks {
                for b in blocks {
                    if !(1..=7).contains(&b.day_of_week) || b.title.trim().is_empty() {
                        continue;
                    }
                    let bid = Uuid::new_v4().to_string();
                    let bcolor = b
                        .color
                        .filter(|c| !c.trim().is_empty())
                        .unwrap_or_else(|| pick_course_color(&b.title));
                    conn.execute(
                        r#"INSERT INTO friend_blocks (id, friend_id, title, course_code, day_of_week, start_time, end_time, room, color)
                           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                        params![
                            bid,
                            id,
                            b.title.trim(),
                            b.course_code.unwrap_or_default().trim(),
                            b.day_of_week as i32,
                            b.start_time.trim(),
                            b.end_time.trim(),
                            b.room.unwrap_or_default().trim(),
                            bcolor
                        ],
                    )?;
                }
            }
        }
        self.get_friend(&id)
    }

    pub fn update_friend(&self, id: &str, req: UpdateFriendRequest) -> AppResult<Friend> {
        let mut f = self.get_friend(id)?;
        if let Some(v) = req.name {
            if !v.trim().is_empty() {
                f.name = v.trim().to_string();
            }
        }
        if let Some(v) = req.university { f.university = v.trim().to_string(); }
        if let Some(v) = req.major { f.major = v.trim().to_string(); }
        if let Some(v) = req.avatar_color { if !v.trim().is_empty() { f.avatar_color = v; } }
        if let Some(v) = req.status { f.status = v; }
        if let Some(v) = req.status_message { f.status_message = v.trim().to_string(); }
        if let Some(v) = req.weekly_study_minutes { f.weekly_study_minutes = v.max(0); }
        if let Some(v) = req.streak_days { f.streak_days = v.max(0); }
        if let Some(v) = req.is_favorite { f.is_favorite = v; }
        if let Some(v) = req.notes { f.notes = v.trim().to_string(); }

        {
            let conn = self.lock()?;
            conn.execute(
                r#"UPDATE friends
                   SET name=?1, university=?2, major=?3, avatar_color=?4, status=?5, status_message=?6,
                       weekly_study_minutes=?7, streak_days=?8, is_favorite=?9, notes=?10
                   WHERE id = ?11"#,
                params![
                    f.name,
                    f.university,
                    f.major,
                    f.avatar_color,
                    f.status,
                    f.status_message,
                    f.weekly_study_minutes,
                    f.streak_days,
                    f.is_favorite as i32,
                    f.notes,
                    id
                ],
            )?;

            if let Some(blocks) = req.blocks {
                conn.execute("DELETE FROM friend_blocks WHERE friend_id = ?1", params![id])?;
                for b in blocks {
                    if !(1..=7).contains(&b.day_of_week) || b.title.trim().is_empty() {
                        continue;
                    }
                    let bid = Uuid::new_v4().to_string();
                    let bcolor = b
                        .color
                        .filter(|c| !c.trim().is_empty())
                        .unwrap_or_else(|| pick_course_color(&b.title));
                    conn.execute(
                        r#"INSERT INTO friend_blocks (id, friend_id, title, course_code, day_of_week, start_time, end_time, room, color)
                           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                        params![
                            bid,
                            id,
                            b.title.trim(),
                            b.course_code.unwrap_or_default().trim(),
                            b.day_of_week as i32,
                            b.start_time.trim(),
                            b.end_time.trim(),
                            b.room.unwrap_or_default().trim(),
                            bcolor
                        ],
                    )?;
                }
            }
        }
        self.get_friend(id)
    }

    pub fn add_friend_blocks(
        &self,
        friend_id: &str,
        replace_existing: bool,
        blocks: Vec<CreateFriendBlockRequest>,
    ) -> AppResult<Friend> {
        let _ = self.get_friend(friend_id)?;
        {
            let conn = self.lock()?;
            if replace_existing {
                conn.execute("DELETE FROM friend_blocks WHERE friend_id = ?1", params![friend_id])?;
            }
            for b in blocks {
                if !(1..=7).contains(&b.day_of_week) || b.title.trim().is_empty() {
                    continue;
                }
                let bid = Uuid::new_v4().to_string();
                let bcolor = b
                    .color
                    .filter(|c| !c.trim().is_empty())
                    .unwrap_or_else(|| pick_course_color(&b.title));
                conn.execute(
                    r#"INSERT INTO friend_blocks (id, friend_id, title, course_code, day_of_week, start_time, end_time, room, color)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                    params![
                        bid,
                        friend_id,
                        b.title.trim(),
                        b.course_code.unwrap_or_default().trim(),
                        b.day_of_week as i32,
                        b.start_time.trim(),
                        b.end_time.trim(),
                        b.room.unwrap_or_default().trim(),
                        bcolor
                    ],
                )?;
            }
        }
        self.get_friend(friend_id)
    }

    pub fn delete_friend(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute(
            "DELETE FROM friends WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Amigo {id}")));
        }
        Ok(())
    }

    pub fn upsert_friend_from_share(&self, payload: FriendSharePayload) -> AppResult<Friend> {
        let existing_id: Option<String> = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT id FROM friends WHERE owner_user_id = ?1 AND friend_code = ?2 AND friend_code != ''",
                params![self.user_id, payload.friend_code],
                |r| r.get(0),
            )
            .optional()?
        };

        let blocks: Vec<CreateFriendBlockRequest> = payload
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

        if let Some(eid) = existing_id {
            self.update_friend(
                &eid,
                UpdateFriendRequest {
                    name: Some(payload.name),
                    university: Some(payload.university),
                    major: Some(payload.major),
                    avatar_color: Some(payload.avatar_color),
                    status: Some(payload.status),
                    status_message: Some(payload.status_message),
                    weekly_study_minutes: Some(payload.weekly_study_minutes),
                    streak_days: Some(payload.streak_days),
                    is_favorite: None,
                    notes: None,
                    blocks: Some(blocks),
                },
            )
        } else {
            self.create_friend(CreateFriendRequest {
                name: payload.name,
                friend_code: Some(payload.friend_code),
                university: Some(payload.university),
                major: Some(payload.major),
                avatar_color: Some(payload.avatar_color),
                status: Some(payload.status),
                status_message: Some(payload.status_message),
                weekly_study_minutes: Some(payload.weekly_study_minutes),
                streak_days: Some(payload.streak_days),
                is_favorite: Some(false),
                notes: None,
                blocks: Some(blocks),
            })
        }
    }

    pub fn match_schedules_with_friends(
        &self,
        friend_ids: &[String],
        min_minutes: i32,
        include_sunday: bool,
    ) -> AppResult<SocialMatchResponse> {
        let profile = self.get_profile()?;
        let my_blocks = self.list_schedule_blocks(None)?;
        let my_courses = self.list_courses(None)?;
        let all_friends = self.list_friends()?;

        let selected: Vec<Friend> = if friend_ids.is_empty() {
            all_friends.into_iter().take(2).collect()
        } else {
            all_friends
                .into_iter()
                .filter(|f| friend_ids.iter().any(|id| id == &f.id))
                .collect()
        };

        Ok(compute_social_match(
            &profile.name,
            &my_blocks,
            &my_courses,
            &selected,
            min_minutes,
            include_sunday,
        ))
    }

    // -------------------------------------------------------------------------
    // Study Groups & Team Deliverables
    // -------------------------------------------------------------------------

    pub fn list_study_groups(&self) -> AppResult<Vec<StudyGroup>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, name, course_name, description, color, member_names_json, due_date, meeting_spot, created_at
               FROM study_groups WHERE owner_user_id = ?1 ORDER BY created_at DESC"#,
        )?;
        let mut groups: Vec<StudyGroup> = stmt
            .query_map(params![self.user_id], |r| {
                let members_json: String = r.get(5)?;
                Ok(StudyGroup {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    course_name: r.get(2)?,
                    description: r.get(3)?,
                    color: r.get(4)?,
                    member_names: serde_json::from_str(&members_json).unwrap_or_default(),
                    due_date: r.get(6)?,
                    meeting_spot: r.get(7)?,
                    deliverables: Vec::new(),
                    progress_percent: 0.0,
                    created_at: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut dstmt = conn.prepare(
            r#"SELECT id, group_id, title, assignee_name, assignee_color, due_date, done, created_at
               FROM group_deliverables ORDER BY done ASC, created_at ASC"#,
        )?;
        let all_dels: Vec<GroupDeliverable> = dstmt
            .query_map([], |r| {
                Ok(GroupDeliverable {
                    id: r.get(0)?,
                    group_id: r.get(1)?,
                    title: r.get(2)?,
                    assignee_name: r.get(3)?,
                    assignee_color: r.get(4)?,
                    due_date: r.get(5)?,
                    done: r.get::<_, i32>(6)? != 0,
                    created_at: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        for g in &mut groups {
            g.deliverables = all_dels
                .iter()
                .filter(|d| d.group_id == g.id)
                .cloned()
                .collect();
            if !g.deliverables.is_empty() {
                let done_cnt = g.deliverables.iter().filter(|d| d.done).count();
                g.progress_percent = ((done_cnt as f64 / g.deliverables.len() as f64) * 100.0).round();
            }
        }
        Ok(groups)
    }

    pub fn create_study_group(&self, req: CreateStudyGroupRequest) -> AppResult<StudyGroup> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::BadRequest("El nombre del grupo es obligatorio".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&name));
        let members_json = serde_json::to_string(&req.member_names).unwrap_or_else(|_| "[]".into());

        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO study_groups
                   (id, owner_user_id, name, course_name, description, color, member_names_json, due_date, meeting_spot, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
                params![
                    id,
                    self.user_id,
                    name,
                    req.course_name.unwrap_or_default().trim(),
                    req.description.unwrap_or_default().trim(),
                    color,
                    members_json,
                    req.due_date,
                    req.meeting_spot.unwrap_or_default().trim(),
                    now
                ],
            )?;
        }
        self.list_study_groups()?
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| AppError::Internal("Grupo no encontrado tras creación".into()))
    }

    pub fn delete_study_group(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute(
            "DELETE FROM study_groups WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Grupo {id}")));
        }
        Ok(())
    }

    pub fn create_group_deliverable(
        &self,
        group_id: &str,
        req: CreateDeliverableRequest,
    ) -> AppResult<GroupDeliverable> {
        let title = req.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::BadRequest("El título del entregable es obligatorio".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let assignee = if req.assignee_name.trim().is_empty() {
            "Yo".to_string()
        } else {
            req.assignee_name.trim().to_string()
        };
        let color = req
            .assignee_color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&assignee));

        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO group_deliverables (id, group_id, title, assignee_name, assignee_color, due_date, done, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)"#,
            params![id, group_id, title, assignee, color, req.due_date, now],
        )?;
        Ok(GroupDeliverable {
            id,
            group_id: group_id.to_string(),
            title,
            assignee_name: assignee,
            assignee_color: color,
            due_date: req.due_date,
            done: false,
            created_at: now,
        })
    }

    pub fn update_group_deliverable(
        &self,
        id: &str,
        req: UpdateDeliverableRequest,
    ) -> AppResult<GroupDeliverable> {
        let conn = self.lock()?;
        let mut del: GroupDeliverable = conn
            .query_row(
                r#"SELECT id, group_id, title, assignee_name, assignee_color, due_date, done, created_at
                   FROM group_deliverables WHERE id = ?1"#,
                params![id],
                |r| {
                    Ok(GroupDeliverable {
                        id: r.get(0)?,
                        group_id: r.get(1)?,
                        title: r.get(2)?,
                        assignee_name: r.get(3)?,
                        assignee_color: r.get(4)?,
                        due_date: r.get(5)?,
                        done: r.get::<_, i32>(6)? != 0,
                        created_at: r.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Entregable {id}")))?;

        if let Some(v) = req.title { if !v.trim().is_empty() { del.title = v.trim().to_string(); } }
        if let Some(v) = req.assignee_name { if !v.trim().is_empty() { del.assignee_name = v.trim().to_string(); } }
        if let Some(v) = req.due_date { del.due_date = if v.trim().is_empty() { None } else { Some(v) }; }
        if let Some(v) = req.done { del.done = v; }

        conn.execute(
            "UPDATE group_deliverables SET title=?1, assignee_name=?2, due_date=?3, done=?4 WHERE id=?5",
            params![del.title, del.assignee_name, del.due_date, del.done as i32, id],
        )?;
        Ok(del)
    }

    pub fn delete_group_deliverable(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM group_deliverables WHERE id = ?1", params![id])?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Live Study Rooms (Synchronized Pomodoro + Chat + Goals)
    // -------------------------------------------------------------------------

    pub fn list_study_rooms(&self) -> AppResult<Vec<StudyRoom>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, code, name, course_name, host_name, timer_state, timer_duration_secs,
                      timer_started_at, timer_remaining_secs, participants_json, created_at
               FROM study_rooms WHERE owner_user_id = ?1 OR owner_user_id = 'default' ORDER BY created_at DESC"#,
        )?;
        let mut rooms: Vec<StudyRoom> = stmt
            .query_map(params![self.user_id], |r| {
                let p_json: String = r.get(9)?;
                let timer_state: String = r.get(5)?;
                let timer_started_at: Option<String> = r.get(7)?;
                let stored_rem: i32 = r.get(8)?;
                let live_rem = compute_live_remaining(&timer_state, timer_started_at.as_deref(), stored_rem);
                Ok(StudyRoom {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    course_name: r.get(3)?,
                    host_name: r.get(4)?,
                    timer_state,
                    timer_duration_secs: r.get(6)?,
                    timer_started_at,
                    timer_remaining_secs: live_rem,
                    participants: serde_json::from_str(&p_json).unwrap_or_default(),
                    messages: Vec::new(),
                    goals: Vec::new(),
                    created_at: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut mstmt = conn.prepare(
            r#"SELECT id, room_id, sender_name, sender_color, kind, body, created_at
               FROM room_messages ORDER BY created_at ASC"#,
        )?;
        let all_msgs: Vec<RoomMessage> = mstmt
            .query_map([], |r| {
                Ok(RoomMessage {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    sender_name: r.get(2)?,
                    sender_color: r.get(3)?,
                    kind: r.get(4)?,
                    body: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut gstmt = conn.prepare(
            r#"SELECT id, room_id, owner_name, text, done, created_at
               FROM room_goals ORDER BY done ASC, created_at ASC"#,
        )?;
        let all_goals: Vec<RoomGoal> = gstmt
            .query_map([], |r| {
                Ok(RoomGoal {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    owner_name: r.get(2)?,
                    text: r.get(3)?,
                    done: r.get::<_, i32>(4)? != 0,
                    created_at: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        for rm in &mut rooms {
            let mut msgs: Vec<RoomMessage> = all_msgs
                .iter()
                .filter(|m| m.room_id == rm.id)
                .cloned()
                .collect();
            if msgs.len() > 80 {
                msgs = msgs.split_off(msgs.len() - 80);
            }
            rm.messages = msgs;
            rm.goals = all_goals
                .iter()
                .filter(|g| g.room_id == rm.id)
                .cloned()
                .collect();
        }
        Ok(rooms)
    }

    pub fn get_study_room(&self, id: &str) -> AppResult<StudyRoom> {
        self.list_study_rooms()?
            .into_iter()
            .find(|r| r.id == id || r.code.eq_ignore_ascii_case(id))
            .ok_or_else(|| AppError::NotFound(format!("Sala de estudio {id}")))
    }

    pub fn create_study_room(&self, req: CreateStudyRoomRequest) -> AppResult<StudyRoom> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::BadRequest("El nombre de la sala es obligatorio".into()));
        }
        let profile = self.get_profile()?;
        let friends = self.list_friends()?;
        let id = Uuid::new_v4().to_string();
        let code = format!("SALA-{}", generate_token(4).to_uppercase());
        let now = Utc::now().to_rfc3339();
        let dur_secs = req.duration_minutes.unwrap_or(25).clamp(5, 120) * 60;

        let mut participants = vec![RoomParticipant {
            name: profile.name.clone(),
            avatar_color: profile.avatar_color.clone(),
            status: "listo".into(),
            goal: format!("Avanzar en {}", req.course_name.as_deref().unwrap_or(&name)),
        }];
        if let Some(invited) = req.invited_friends {
            for inv in invited {
                if let Some(f) = friends.iter().find(|x| x.id == inv || x.name == inv) {
                    participants.push(RoomParticipant {
                        name: f.name.clone(),
                        avatar_color: f.avatar_color.clone(),
                        status: "listo".into(),
                        goal: if f.status_message.is_empty() {
                            "Preparando sesión".into()
                        } else {
                            f.status_message.clone()
                        },
                    });
                }
            }
        }

        let p_json = serde_json::to_string(&participants).unwrap_or_else(|_| "[]".into());
        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO study_rooms
                   (id, owner_user_id, code, name, course_name, host_name, timer_state, timer_duration_secs,
                    timer_started_at, timer_remaining_secs, participants_json, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'idle', ?7, NULL, ?7, ?8, ?9)"#,
                params![
                    id,
                    self.user_id,
                    code,
                    name,
                    req.course_name.unwrap_or_else(|| "Estudio general".into()),
                    profile.name,
                    dur_secs,
                    p_json,
                    now
                ],
            )?;
            let mid = Uuid::new_v4().to_string();
            conn.execute(
                r#"INSERT INTO room_messages (id, room_id, sender_name, sender_color, kind, body, created_at)
                   VALUES (?1, ?2, 'Ateneo', '#1E4D6B', 'system', ?3, ?4)"#,
                params![
                    mid,
                    id,
                    format!("Sala {} creada por {}. ¡Definan sus metas y arranquen el bloque!", code, profile.name),
                    now
                ],
            )?;
        }
        self.get_study_room(&id)
    }

    pub fn delete_study_room(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute("DELETE FROM study_rooms WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Sala {id}")));
        }
        Ok(())
    }

    pub fn join_study_room(&self, room_id: &str, req: RoomJoinRequest) -> AppResult<StudyRoom> {
        let mut room = self.get_study_room(room_id)?;
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::BadRequest("El nombre es obligatorio".into()));
        }
        let color = req
            .avatar_color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&name));
        let goal = req.goal.unwrap_or_else(|| "Enfocado en la sesión".into());

        if let Some(existing) = room.participants.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&name)) {
            existing.goal = goal;
            existing.status = if room.timer_state == "focus" {
                "enfocado".into()
            } else {
                "listo".into()
            };
        } else {
            room.participants.push(RoomParticipant {
                name: name.clone(),
                avatar_color: color.clone(),
                status: if room.timer_state == "focus" {
                    "enfocado".into()
                } else {
                    "listo".into()
                },
                goal,
            });
        }

        let p_json = serde_json::to_string(&room.participants).unwrap_or_else(|_| "[]".into());
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE study_rooms SET participants_json = ?1 WHERE id = ?2",
                params![p_json, room.id],
            )?;
            let mid = Uuid::new_v4().to_string();
            conn.execute(
                r#"INSERT INTO room_messages (id, room_id, sender_name, sender_color, kind, body, created_at)
                   VALUES (?1, ?2, ?3, ?4, 'system', ?5, ?6)"#,
                params![mid, room.id, name, color, format!("{name} se unió a la sala de estudio."), now],
            )?;
        }
        self.get_study_room(&room.id)
    }

    pub fn control_room_timer(
        &self,
        room_id: &str,
        action: &str,
        duration_minutes: Option<i32>,
        actor_name: Option<&str>,
    ) -> AppResult<StudyRoom> {
        let mut room = self.get_study_room(room_id)?;
        let now = Utc::now().to_rfc3339();
        let actor = actor_name.unwrap_or(&room.host_name).to_string();

        let (new_state, new_dur, new_started, new_rem, sys_msg) = match action {
            "start_focus" => {
                let dur = duration_minutes
                    .map(|m| m.clamp(5, 120) * 60)
                    .unwrap_or(if room.timer_state == "idle" && room.timer_remaining_secs > 0 && room.timer_remaining_secs < room.timer_duration_secs {
                        room.timer_duration_secs
                    } else {
                        room.timer_duration_secs.max(25 * 60)
                    });
                let rem = if duration_minutes.is_some() || room.timer_remaining_secs <= 0 || room.timer_state == "break" {
                    dur
                } else {
                    room.timer_remaining_secs
                };
                for p in &mut room.participants {
                    p.status = "enfocado".into();
                }
                (
                    "focus".to_string(),
                    dur,
                    Some(now.clone()),
                    rem,
                    format!("{actor} inició un bloque de enfoque sincronizado ({} min).", dur / 60),
                )
            }
            "start_break" => {
                let dur = duration_minutes.unwrap_or(5).clamp(2, 30) * 60;
                for p in &mut room.participants {
                    p.status = "descanso".into();
                }
                (
                    "break".to_string(),
                    dur,
                    Some(now.clone()),
                    dur,
                    format!("{actor} activó un descanso grupal de {} min ☕.", dur / 60),
                )
            }
            "pause" => {
                let rem = room.timer_remaining_secs;
                for p in &mut room.participants {
                    p.status = "listo".into();
                }
                (
                    "idle".to_string(),
                    room.timer_duration_secs,
                    None,
                    rem,
                    format!("{actor} pausó el temporizador ({:02}:{:02} restantes).", rem / 60, rem % 60),
                )
            }
            _ => {
                let dur = duration_minutes.map(|m| m.clamp(5, 120) * 60).unwrap_or(25 * 60);
                for p in &mut room.participants {
                    p.status = "listo".into();
                }
                (
                    "idle".to_string(),
                    dur,
                    None,
                    dur,
                    format!("{actor} reinició el temporizador a {} min.", dur / 60),
                )
            }
        };

        let p_json = serde_json::to_string(&room.participants).unwrap_or_else(|_| "[]".into());
        {
            let conn = self.lock()?;
            conn.execute(
                r#"UPDATE study_rooms
                   SET timer_state=?1, timer_duration_secs=?2, timer_started_at=?3,
                       timer_remaining_secs=?4, participants_json=?5
                   WHERE id = ?6"#,
                params![new_state, new_dur, new_started, new_rem, p_json, room.id],
            )?;
            let mid = Uuid::new_v4().to_string();
            conn.execute(
                r#"INSERT INTO room_messages (id, room_id, sender_name, sender_color, kind, body, created_at)
                   VALUES (?1, ?2, 'Ateneo', '#1E4D6B', 'system', ?3, ?4)"#,
                params![mid, room.id, sys_msg, now],
            )?;
        }
        self.get_study_room(&room.id)
    }

    pub fn post_room_message(
        &self,
        room_id: &str,
        req: PostRoomMessageRequest,
    ) -> AppResult<RoomMessage> {
        let room = self.get_study_room(room_id)?;
        let body = req.body.trim().to_string();
        if body.is_empty() {
            return Err(AppError::BadRequest("El mensaje está vacío".into()));
        }
        let profile = self.get_profile()?;
        let sender = req
            .sender_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(profile.name);
        let color = req
            .sender_color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or(profile.avatar_color);
        let kind = req.kind.unwrap_or_else(|| "chat".into());
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO room_messages (id, room_id, sender_name, sender_color, kind, body, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#,
            params![id, room.id, sender, color, kind, body, now],
        )?;
        Ok(RoomMessage {
            id,
            room_id: room.id,
            sender_name: sender,
            sender_color: color,
            kind,
            body,
            created_at: now,
        })
    }

    pub fn add_room_goal(&self, room_id: &str, req: AddRoomGoalRequest) -> AppResult<RoomGoal> {
        let room = self.get_study_room(room_id)?;
        let text = req.text.trim().to_string();
        if text.is_empty() {
            return Err(AppError::BadRequest("Escribe una meta concreta".into()));
        }
        let profile = self.get_profile()?;
        let owner = req
            .owner_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(profile.name);
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO room_goals (id, room_id, owner_name, text, done, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![id, room.id, owner, text, now],
        )?;
        Ok(RoomGoal {
            id,
            room_id: room.id,
            owner_name: owner,
            text,
            done: false,
            created_at: now,
        })
    }

    pub fn toggle_room_goal(&self, goal_id: &str, done: bool) -> AppResult<RoomGoal> {
        let conn = self.lock()?;
        let affected = conn.execute(
            "UPDATE room_goals SET done = ?1 WHERE id = ?2",
            params![done as i32, goal_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Meta {goal_id}")));
        }
        conn.query_row(
            "SELECT id, room_id, owner_name, text, done, created_at FROM room_goals WHERE id = ?1",
            params![goal_id],
            |r| {
                Ok(RoomGoal {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    owner_name: r.get(2)?,
                    text: r.get(3)?,
                    done: r.get::<_, i32>(4)? != 0,
                    created_at: r.get(5)?,
                })
            },
        )
        .map_err(AppError::from)
    }

    // -------------------------------------------------------------------------
    // Study Packs Export / Import (Notes + Flashcards sharing with friends)
    // -------------------------------------------------------------------------

    pub fn build_study_pack(
        &self,
        title: Option<String>,
        course_name: Option<String>,
        note_ids: Option<Vec<String>>,
        flashcard_ids: Option<Vec<String>>,
    ) -> AppResult<StudyPackPayload> {
        let profile = self.get_profile()?;
        let all_notes = self.list_notes()?;
        let all_cards = self.list_flashcards()?;

        let selected_notes: Vec<StudyPackNote> = all_notes
            .into_iter()
            .filter(|n| {
                if let Some(ref ids) = note_ids {
                    ids.iter().any(|i| i == &n.id)
                } else if let Some(ref cn) = course_name {
                    cn.is_empty() || n.course_name.eq_ignore_ascii_case(cn)
                } else {
                    true
                }
            })
            .map(|n| StudyPackNote {
                title: n.title,
                course_name: n.course_name,
                content: n.content,
                tags: n.tags,
            })
            .collect();

        let selected_cards: Vec<StudyPackCard> = all_cards
            .into_iter()
            .filter(|c| {
                if let Some(ref ids) = flashcard_ids {
                    ids.iter().any(|i| i == &c.id)
                } else if let Some(ref cn) = course_name {
                    cn.is_empty() || c.course_name.eq_ignore_ascii_case(cn)
                } else {
                    true
                }
            })
            .map(|c| StudyPackCard {
                course_name: c.course_name,
                front: c.front,
                back: c.back,
            })
            .collect();

        let cn_label = course_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Pack Académico".into());
        let pack_title = title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Pack de estudio · {cn_label}"));

        Ok(StudyPackPayload {
            version: 1,
            title: pack_title,
            author_name: profile.name,
            course_name: cn_label,
            notes: selected_notes,
            flashcards: selected_cards,
        })
    }

    pub fn import_study_pack(&self, pack: StudyPackPayload) -> AppResult<(usize, usize)> {
        let courses = self.list_courses(None)?;
        let find_course_id = |name: &str| -> Option<String> {
            courses
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map(|c| c.id.clone())
        };

        let mut notes_cnt = 0;
        for n in pack.notes {
            let cid = find_course_id(&n.course_name);
            let mut tags = n.tags;
            let from_tag = format!("de:{}", pack.author_name);
            if !tags.contains(&from_tag) {
                tags.push(from_tag);
            }
            self.upsert_note(UpsertNoteRequest {
                id: None,
                course_id: cid,
                course_name: Some(n.course_name),
                title: n.title,
                content: n.content,
                tags: Some(tags),
                pinned: Some(false),
            })?;
            notes_cnt += 1;
        }

        let mut cards_cnt = 0;
        for c in pack.flashcards {
            let cid = find_course_id(&c.course_name);
            self.create_flashcard(CreateFlashcardRequest {
                course_id: cid,
                course_name: Some(c.course_name),
                front: c.front,
                back: c.back,
            })?;
            cards_cnt += 1;
        }

        Ok((notes_cnt, cards_cnt))
    }

    // -------------------------------------------------------------------------
    // Social Overview & Academic Analytics
    // -------------------------------------------------------------------------

    pub fn get_academic_analytics(&self) -> AppResult<AcademicAnalytics> {
        let prefs = self.get_notification_prefs()?;
        let tz: Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let today = Utc::now().with_timezone(&tz).date_naive();
        let profile = self.get_profile()?;
        let grades = self.get_academic_grades_overview()?;
        let blocks = self.list_schedule_blocks(None)?;
        let events = self.list_events(None)?;
        let tasks = self.list_tasks(None)?;
        let sessions = self.list_study_sessions()?;
        let flashcards = self.list_flashcards()?;

        Ok(compute_academic_analytics(
            today,
            &grades,
            &blocks,
            &events,
            &tasks,
            &sessions,
            &flashcards,
            profile.weekly_goal_minutes,
        ))
    }

    pub fn get_social_overview(&self) -> AppResult<SocialOverview> {
        let profile = self.get_profile()?;
        let friends = self.list_friends()?;
        let study_groups = self.list_study_groups()?;
        let study_rooms = self.list_study_rooms()?;
        let analytics = self.get_academic_analytics()?;

        let prefs = self.get_notification_prefs()?;
        let tz: Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let local_now = Utc::now().with_timezone(&tz);
        let weekday = local_now.date_naive().weekday().number_from_monday() as u8;
        let now_mins = (local_now.hour() * 60 + local_now.minute()) as i32;

        let free_right_now: Vec<Friend> = friends
            .iter()
            .filter(|f| is_friend_free_at(f, weekday, now_mins))
            .cloned()
            .collect();

        let (my_level, my_g_streak, my_pet, my_frame, my_title) = self.get_gamification_badge();
        let mut leaderboard = vec![LeaderboardEntry {
            id: "me".into(),
            name: format!("{} (Tú)", profile.name),
            avatar_color: profile.avatar_color.clone(),
            is_me: true,
            status: profile.status.clone(),
            status_message: profile.status_message.clone(),
            weekly_study_minutes: analytics.weekly_study_minutes,
            streak_days: analytics.current_streak_days.max(my_g_streak),
            level: my_level,
            pet_id: my_pet,
            equipped_frame: my_frame,
            equipped_title: my_title,
            rank: 0,
        }];
        for f in &friends {
            leaderboard.push(LeaderboardEntry {
                id: f.id.clone(),
                name: f.name.clone(),
                avatar_color: f.avatar_color.clone(),
                is_me: false,
                status: f.status.clone(),
                status_message: f.status_message.clone(),
                weekly_study_minutes: f.weekly_study_minutes,
                streak_days: f.streak_days,
                level: f.level,
                pet_id: f.pet_id.clone(),
                equipped_frame: f.equipped_frame.clone(),
                equipped_title: f.equipped_title.clone(),
                rank: 0,
            });
        }
        leaderboard.sort_by(|a, b| {
            b.weekly_study_minutes
                .cmp(&a.weekly_study_minutes)
                .then_with(|| b.streak_days.cmp(&a.streak_days))
        });
        for (i, entry) in leaderboard.iter_mut().enumerate() {
            entry.rank = i + 1;
        }

        let friend_circles = self.list_friend_circles()?;
        let assignments = self.list_friend_assignments()?;

        Ok(SocialOverview {
            profile,
            friends,
            study_groups,
            study_rooms,
            leaderboard,
            free_right_now,
            friend_circles,
            assignments,
        })
    }

    // -------------------------------------------------------------------------
    // Full Transactional Backup Restore (v1.0 & v2.0 compatible)
    // -------------------------------------------------------------------------

    pub fn restore_full_backup(&self, payload: FullBackupPayload) -> AppResult<BackupRestoreSummary> {
        if payload.semesters.is_empty() {
            return Err(AppError::BadRequest(
                "El respaldo JSON no contiene ningún semestre válido".into(),
            ));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        // Wipe existing domain tables for current user cleanly
        tx.execute("DELETE FROM study_rooms WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM study_groups WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM friend_circles WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM friend_assignments WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM friends WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM flashcards WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM notes WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM study_sessions WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM voice_captures WHERE owner_user_id = ?1", params![self.user_id])?;
        tx.execute("DELETE FROM semesters WHERE owner_user_id = ?1", params![self.user_id])?;

        for s in &payload.semesters {
            tx.execute(
                r#"INSERT INTO semesters (id, owner_user_id, name, start_date, end_date, timezone, grade_scale_max, passing_grade, is_active, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
                params![
                    s.id, self.user_id, s.name, s.start_date, s.end_date, s.timezone, s.grade_scale_max,
                    s.passing_grade, s.is_active as i32, s.created_at
                ],
            )?;
        }

        for c in &payload.courses {
            tx.execute(
                r#"INSERT INTO courses (id, semester_id, code, name, professor, room, credits, color, absences, max_absences, target_grade, notes_summary, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"#,
                params![
                    c.id, c.semester_id, c.code, c.name, c.professor, c.room, c.credits, c.color,
                    c.absences, c.max_absences, c.target_grade, c.notes_summary, c.created_at
                ],
            )?;
        }

        for b in &payload.schedule_blocks {
            tx.execute(
                r#"INSERT INTO schedule_blocks (id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
                params![
                    b.id, b.semester_id, b.course_id, b.title, b.course_code, b.day_of_week as i32,
                    b.start_time, b.end_time, b.room, b.professor, b.block_type, b.color, b.notes, b.created_at
                ],
            )?;
        }

        for ev in &payload.events {
            let rem_json = serde_json::to_string(&ev.reminder_minutes).unwrap_or_else(|_| "[60,15]".into());
            tx.execute(
                r#"INSERT INTO events (id, semester_id, course_id, title, course_name, category, event_date, start_time, end_time, location, description, priority, recurrence_rule, reminder_minutes_json, weight_percent, source, original_transcript, audio_url, completed, color, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)"#,
                params![
                    ev.id, ev.semester_id, ev.course_id, ev.title, ev.course_name, ev.category,
                    ev.event_date, ev.start_time, ev.end_time, ev.location, ev.description,
                    ev.priority, ev.recurrence_rule, rem_json, ev.weight_percent, ev.source,
                    ev.original_transcript, ev.audio_url, ev.completed as i32, ev.color, ev.created_at
                ],
            )?;
        }

        for g in &payload.grade_items {
            tx.execute(
                r#"INSERT INTO grade_items (id, course_id, name, weight_percent, score, max_score, due_date, notes, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                params![
                    g.id, g.course_id, g.name, g.weight_percent, g.score, g.max_score,
                    g.due_date, g.notes, g.created_at
                ],
            )?;
        }

        for t in &payload.tasks {
            let cl_json = serde_json::to_string(&t.checklist).unwrap_or_else(|_| "[]".into());
            tx.execute(
                r#"INSERT INTO tasks (id, semester_id, course_id, course_name, title, description, status, priority, due_date, due_time, estimated_minutes, checklist_json, color, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"#,
                params![
                    t.id, t.semester_id, t.course_id, t.course_name, t.title, t.description,
                    t.status, t.priority, t.due_date, t.due_time, t.estimated_minutes,
                    cl_json, t.color, t.created_at
                ],
            )?;
        }

        for ss in &payload.study_sessions {
            tx.execute(
                r#"INSERT INTO study_sessions (id, owner_user_id, course_id, course_name, mode, duration_minutes, notes, completed_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
                params![
                    ss.id, self.user_id, ss.course_id, ss.course_name, ss.mode, ss.duration_minutes,
                    ss.notes, ss.completed_at
                ],
            )?;
        }

        for n in &payload.notes {
            let tags_json = serde_json::to_string(&n.tags).unwrap_or_else(|_| "[]".into());
            tx.execute(
                r#"INSERT INTO notes (id, owner_user_id, course_id, course_name, title, content, tags_json, pinned, updated_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                params![
                    n.id, self.user_id, n.course_id, n.course_name, n.title, n.content, tags_json,
                    n.pinned as i32, n.updated_at
                ],
            )?;
        }

        for fc in &payload.flashcards {
            tx.execute(
                r#"INSERT INTO flashcards (id, owner_user_id, course_id, course_name, front, back, repetitions, ease_factor, interval_days, next_review, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"#,
                params![
                    fc.id, self.user_id, fc.course_id, fc.course_name, fc.front, fc.back, fc.repetitions,
                    fc.ease_factor, fc.interval_days, fc.next_review, fc.created_at
                ],
            )?;
        }

        if let Some(ref p) = payload.profile {
            tx.execute(
                r#"UPDATE user_profiles
                   SET name=?1, friend_code=?2, university=?3, major=?4, avatar_color=?5, status=?6, status_message=?7, weekly_goal_minutes=?8, schedule_visibility=?9, social_seeded=1
                   WHERE user_id = ?10"#,
                params![
                    p.name, p.friend_code, p.university, p.major, p.avatar_color, p.status,
                    p.status_message, p.weekly_goal_minutes, p.schedule_visibility, self.user_id
                ],
            )?;
        }

        for f in &payload.friends {
            tx.execute(
                r#"INSERT INTO friends (id, owner_user_id, linked_user_id, name, friend_code, university, major, avatar_color, status, status_message, weekly_study_minutes, streak_days, is_favorite, notes, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)"#,
                params![
                    f.id, self.user_id, f.linked_user_id, f.name, f.friend_code, f.university, f.major, f.avatar_color, f.status,
                    f.status_message, f.weekly_study_minutes, f.streak_days, f.is_favorite as i32,
                    f.notes, f.created_at
                ],
            )?;
            for b in &f.blocks {
                tx.execute(
                    r#"INSERT INTO friend_blocks (id, friend_id, title, course_code, day_of_week, start_time, end_time, room, color)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
                    params![
                        b.id, f.id, b.title, b.course_code, b.day_of_week as i32,
                        b.start_time, b.end_time, b.room, b.color
                    ],
                )?;
            }
        }

        for g in &payload.study_groups {
            let mj = serde_json::to_string(&g.member_names).unwrap_or_else(|_| "[]".into());
            tx.execute(
                r#"INSERT INTO study_groups (id, owner_user_id, name, course_name, description, color, member_names_json, due_date, meeting_spot, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
                params![
                    g.id, self.user_id, g.name, g.course_name, g.description, g.color, mj, g.due_date,
                    g.meeting_spot, g.created_at
                ],
            )?;
            for d in &g.deliverables {
                tx.execute(
                    r#"INSERT INTO group_deliverables (id, group_id, title, assignee_name, assignee_color, due_date, done, created_at)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
                    params![
                        d.id, g.id, d.title, d.assignee_name, d.assignee_color, d.due_date,
                        d.done as i32, d.created_at
                    ],
                )?;
            }
        }

        tx.commit()?;

        Ok(BackupRestoreSummary {
            semesters: payload.semesters.len(),
            courses: payload.courses.len(),
            schedule_blocks: payload.schedule_blocks.len(),
            events: payload.events.len(),
            grade_items: payload.grade_items.len(),
            tasks: payload.tasks.len(),
            study_sessions: payload.study_sessions.len(),
            notes: payload.notes.len(),
            flashcards: payload.flashcards.len(),
            friends: payload.friends.len(),
            study_groups: payload.study_groups.len(),
        })
    }

    // -------------------------------------------------------------------------
    // Demo Social Circle, Study Groups, Live Room & Historical Heatmap Seed
    // -------------------------------------------------------------------------

    pub fn ensure_initial_social_seed(&self) -> AppResult<()> {
        let already_seeded: i32 = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT social_seeded FROM user_profiles WHERE user_id = ?1",
                params![self.user_id],
                |r| r.get(0),
            )
            .unwrap_or(1)
        };
        if already_seeded == 0 {
            self.seed_demo_social()?;
        }
        Ok(())
    }

    pub fn seed_demo_social(&self) -> AppResult<()> {
        let today = Utc::now().date_naive();
        let in_4_days = (today + Duration::days(4)).format("%Y-%m-%d").to_string();
        let in_7_days = (today + Duration::days(7)).format("%Y-%m-%d").to_string();

        {
            let conn = self.lock()?;
            conn.execute("DELETE FROM study_rooms WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM study_groups WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM friend_circles WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM friend_assignments WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("DELETE FROM friends WHERE owner_user_id = ?1", params![self.user_id])?;
            conn.execute("UPDATE user_profiles SET social_seeded = 1 WHERE user_id = ?1", params![self.user_id])?;
        }

        // Seed 3 realistic university friends with overlapping schedules & shared subjects
        let val = self.create_friend(CreateFriendRequest {
            name: "Valentina Rojas".into(),
            friend_code: Some("ATENEO-VAL7".into()),
            university: Some("Facultad de Ingeniería".into()),
            major: Some("Ingeniería de Sistemas".into()),
            avatar_color: Some("#7A3B5E".into()),
            status: Some("estudiando".into()),
            status_message: Some("Repasando optimización para el parcial de Cálculo".into()),
            weekly_study_minutes: Some(265),
            streak_days: Some(6),
            is_favorite: Some(true),
            notes: Some("Compañera de Cálculo Diferencial y proyecto de Álgebra".into()),
            blocks: Some(vec![
                CreateFriendBlockRequest {
                    title: "Cálculo Diferencial".into(),
                    course_code: Some("MAT-1210".into()),
                    day_of_week: 1,
                    start_time: "07:00".into(),
                    end_time: "09:00".into(),
                    room: Some("Edificio 67 · Salón 302".into()),
                    color: Some("#1E4D6B".into()),
                },
                CreateFriendBlockRequest {
                    title: "Cálculo Diferencial".into(),
                    course_code: Some("MAT-1210".into()),
                    day_of_week: 3,
                    start_time: "07:00".into(),
                    end_time: "09:00".into(),
                    room: Some("Edificio 67 · Salón 302".into()),
                    color: Some("#1E4D6B".into()),
                },
                CreateFriendBlockRequest {
                    title: "Probabilidad y Estadística".into(),
                    course_code: Some("EST-2100".into()),
                    day_of_week: 2,
                    start_time: "09:00".into(),
                    end_time: "11:00".into(),
                    room: Some("Edificio 45 · Salón 104".into()),
                    color: Some("#2C6E73".into()),
                },
                CreateFriendBlockRequest {
                    title: "Álgebra Lineal".into(),
                    course_code: Some("MAT-1150".into()),
                    day_of_week: 2,
                    start_time: "14:00".into(),
                    end_time: "16:00".into(),
                    room: Some("Edificio 67 · Salón 210".into()),
                    color: Some("#9A6B2F".into()),
                },
                CreateFriendBlockRequest {
                    title: "Bases de Datos".into(),
                    course_code: Some("ISIS-2304".into()),
                    day_of_week: 4,
                    start_time: "09:00".into(),
                    end_time: "11:00".into(),
                    room: Some("Edificio 51 · Lab 202".into()),
                    color: Some("#3B5B78".into()),
                },
            ]),
        })?;

        let mat = self.create_friend(CreateFriendRequest {
            name: "Mateo Herrera".into(),
            friend_code: Some("ATENEO-MAT3".into()),
            university: Some("Facultad de Ingeniería".into()),
            major: Some("Ciencias de la Computación".into()),
            avatar_color: Some("#2D6A4F".into()),
            status: Some("disponible".into()),
            status_message: Some("En la biblioteca central · disponible para almorzar".into()),
            weekly_study_minutes: Some(210),
            streak_days: Some(4),
            is_favorite: Some(true),
            notes: Some("Compañero del equipo de Árboles AVL en Estructuras de Datos".into()),
            blocks: Some(vec![
                CreateFriendBlockRequest {
                    title: "Estructuras de Datos".into(),
                    course_code: Some("ISIS-1221".into()),
                    day_of_week: 1,
                    start_time: "10:00".into(),
                    end_time: "12:00".into(),
                    room: Some("Edificio 51 · Salón 301".into()),
                    color: Some("#2D6A4F".into()),
                },
                CreateFriendBlockRequest {
                    title: "Estructuras de Datos".into(),
                    course_code: Some("ISIS-1221".into()),
                    day_of_week: 4,
                    start_time: "14:00".into(),
                    end_time: "16:00".into(),
                    room: Some("Edificio 51 · Lab 404".into()),
                    color: Some("#2D6A4F".into()),
                },
                CreateFriendBlockRequest {
                    title: "Arquitectura de Computadores".into(),
                    course_code: Some("ISIS-2104".into()),
                    day_of_week: 3,
                    start_time: "10:00".into(),
                    end_time: "12:00".into(),
                    room: Some("Edificio 51 · Salón 308".into()),
                    color: Some("#7A3B5E".into()),
                },
                CreateFriendBlockRequest {
                    title: "Matemática Discreta".into(),
                    course_code: Some("MAT-1400".into()),
                    day_of_week: 2,
                    start_time: "10:00".into(),
                    end_time: "12:00".into(),
                    room: Some("Edificio 67 · Salón 112".into()),
                    color: Some("#5B6E2D".into()),
                },
                CreateFriendBlockRequest {
                    title: "Arquitectura de Computadores".into(),
                    course_code: Some("ISIS-2104".into()),
                    day_of_week: 5,
                    start_time: "11:00".into(),
                    end_time: "13:00".into(),
                    room: Some("Edificio 51 · Salón 308".into()),
                    color: Some("#7A3B5E".into()),
                },
            ]),
        })?;

        let cam = self.create_friend(CreateFriendRequest {
            name: "Camila Torres".into(),
            friend_code: Some("ATENEO-CAM9".into()),
            university: Some("Facultad de Ciencias".into()),
            major: Some("Ingeniería Física".into()),
            avatar_color: Some("#C84B31".into()),
            status: Some("disponible".into()),
            status_message: Some("Preparando laboratorio de plano inclinado".into()),
            weekly_study_minutes: Some(185),
            streak_days: Some(3),
            is_favorite: Some(false),
            notes: Some("Grupo de laboratorio de Física Mecánica".into()),
            blocks: Some(vec![
                CreateFriendBlockRequest {
                    title: "Física Mecánica".into(),
                    course_code: Some("FIS-1102".into()),
                    day_of_week: 2,
                    start_time: "11:00".into(),
                    end_time: "13:00".into(),
                    room: Some("Edificio 52 · Salón 205".into()),
                    color: Some("#C84B31".into()),
                },
                CreateFriendBlockRequest {
                    title: "Física Mecánica".into(),
                    course_code: Some("FIS-1102".into()),
                    day_of_week: 4,
                    start_time: "11:00".into(),
                    end_time: "13:00".into(),
                    room: Some("Edificio 52 · Salón 205".into()),
                    color: Some("#C84B31".into()),
                },
                CreateFriendBlockRequest {
                    title: "Laboratorio Física Mecánica".into(),
                    course_code: Some("FIS-1102".into()),
                    day_of_week: 5,
                    start_time: "09:00".into(),
                    end_time: "11:00".into(),
                    room: Some("Edificio 52 · Lab Física 2".into()),
                    color: Some("#C84B31".into()),
                },
                CreateFriendBlockRequest {
                    title: "Química General".into(),
                    course_code: Some("QUI-1010".into()),
                    day_of_week: 1,
                    start_time: "14:00".into(),
                    end_time: "16:00".into(),
                    room: Some("Edificio 40 · Salón 201".into()),
                    color: Some("#8A4B2A".into()),
                },
            ]),
        })?;

        // Seed 2 collaborative study groups with deliverables
        let _ = self.create_friend_circle(crate::models::CreateFriendCircleRequest {
            name: "Parche de Ingeniería".into(),
            description: Some("Grupo para almorzar, socializar y repasar parciales entre clases".into()),
            color: Some("#2D6A4F".into()),
            friend_ids: vec![val.id.clone(), mat.id.clone(), cam.id.clone()],
        });
        let _ = self.create_friend_circle(crate::models::CreateFriendCircleRequest {
            name: "Dupla Cálculo & AVL".into(),
            description: Some("Compañeros de proyecto y talleres".into()),
            color: Some("#1E4D6B".into()),
            friend_ids: vec![val.id.clone(), mat.id.clone()],
        });

        let _ = self.create_friend_assignment(crate::models::CreateFriendAssignmentRequest {
            title: "Almuerzo y pausa para socializar".into(),
            purpose: Some("socializar".into()),
            day_of_week: Some(3),
            event_date: None,
            start_time: "12:00".into(),
            end_time: "13:30".into(),
            location: Some("Cafetería Central · Mesas del jardín".into()),
            notes: Some("Hueco libre en común para desconectar y almorzar juntos.".into()),
            recurrence: Some("weekly".into()),
            friend_ids: vec![val.id.clone(), mat.id.clone()],
            add_to_schedule: Some(false),
            color: Some("#2D6A4F".into()),
        });
        let _ = self.create_friend_assignment(crate::models::CreateFriendAssignmentRequest {
            title: "Trabajo en grupo: Árboles AVL".into(),
            purpose: Some("trabajo".into()),
            day_of_week: Some(4),
            event_date: None,
            start_time: "16:00".into(),
            end_time: "18:00".into(),
            location: Some("Biblioteca Central · Sala Grupal 4".into()),
            notes: Some("Traer portátil para correr los benchmarks y revisar diapositivas.".into()),
            recurrence: Some("once".into()),
            friend_ids: vec![val.id.clone(), mat.id.clone()],
            add_to_schedule: Some(false),
            color: Some("#1E4D6B".into()),
        });

        let g1 = self.create_study_group(CreateStudyGroupRequest {
            name: "Equipo Árboles AVL y Benchmarks".into(),
            course_name: Some("Estructuras de Datos".into()),
            description: Some("Implementación completa en Rust/C++, pruebas de estrés con 100k inserciones y presentación final.".into()),
            color: Some("#2D6A4F".into()),
            member_names: vec!["Yo".into(), mat.name.clone(), val.name.clone()],
            due_date: Some(in_4_days.clone()),
            meeting_spot: Some("Biblioteca Central · Sala Grupal 4".into()),
        })?;
        let d1 = self.create_group_deliverable(
            &g1.id,
            CreateDeliverableRequest {
                title: "Definir estructura del nodo y factor de balance".into(),
                assignee_name: "Mateo Herrera".into(),
                assignee_color: Some(mat.avatar_color.clone()),
                due_date: Some(in_4_days.clone()),
            },
        )?;
        self.update_group_deliverable(
            &d1.id,
            UpdateDeliverableRequest {
                title: None,
                assignee_name: None,
                due_date: None,
                done: Some(true),
            },
        )?;
        self.create_group_deliverable(
            &g1.id,
            CreateDeliverableRequest {
                title: "Implementar rotaciones dobles LR y RL con tests".into(),
                assignee_name: "Yo".into(),
                assignee_color: Some("#1E4D6B".into()),
                due_date: Some(in_4_days.clone()),
            },
        )?;
        self.create_group_deliverable(
            &g1.id,
            CreateDeliverableRequest {
                title: "Gráficas comparativas AVL vs ABB y diapositivas".into(),
                assignee_name: "Valentina Rojas".into(),
                assignee_color: Some(val.avatar_color.clone()),
                due_date: Some(in_4_days),
            },
        )?;

        let g2 = self.create_study_group(CreateStudyGroupRequest {
            name: "Maratón Parcial 2 de Cálculo".into(),
            course_name: Some("Cálculo Diferencial".into()),
            description: Some("Simulacro cronometrado de 2 horas con parciales de semestres anteriores.".into()),
            color: Some("#1E4D6B".into()),
            member_names: vec!["Yo".into(), val.name.clone(), cam.name.clone()],
            due_date: Some(in_7_days.clone()),
            meeting_spot: Some("Café de Ingeniería · Mesas exteriores".into()),
        })?;
        self.create_group_deliverable(
            &g2.id,
            CreateDeliverableRequest {
                title: "Recopilar 3 parciales pasados de optimización".into(),
                assignee_name: "Valentina Rojas".into(),
                assignee_color: Some(val.avatar_color.clone()),
                due_date: Some(in_7_days.clone()),
            },
        )?;
        self.create_group_deliverable(
            &g2.id,
            CreateDeliverableRequest {
                title: "Hoja resumen de derivadas implícitas y L'Hôpital".into(),
                assignee_name: "Yo".into(),
                assignee_color: Some("#1E4D6B".into()),
                due_date: Some(in_7_days),
            },
        )?;

        // Seed 1 active live study room
        let room = self.create_study_room(CreateStudyRoomRequest {
            name: "Mesa de Estudio · Pre-Parciales".into(),
            course_name: Some("Cálculo Diferencial".into()),
            duration_minutes: Some(25),
            invited_friends: Some(vec![val.id.clone(), mat.id.clone()]),
        })?;
        let rg1 = self.add_room_goal(
            &room.id,
            AddRoomGoalRequest {
                owner_name: Some("Valentina Rojas".into()),
                text: "Resolver ejercicios 17–25 de optimización (Stewart)".into(),
            },
        )?;
        self.toggle_room_goal(&rg1.id, true)?;
        self.add_room_goal(
            &room.id,
            AddRoomGoalRequest {
                owner_name: Some("Mateo Herrera".into()),
                text: "Terminar pruebas de rotaciones RL en árbol AVL".into(),
            },
        )?;
        self.add_room_goal(
            &room.id,
            AddRoomGoalRequest {
                owner_name: None,
                text: "Repasar tarjetas SM-2 y resolver taller de derivadas".into(),
            },
        )?;
        self.post_room_message(
            &room.id,
            PostRoomMessageRequest {
                sender_name: Some("Valentina Rojas".into()),
                sender_color: Some(val.avatar_color.clone()),
                kind: Some("chat".into()),
                body: "¡Listos para un bloque de 25 min sin celular? Al terminar comparamos el punto 21!".into(),
            },
        )?;
        self.post_room_message(
            &room.id,
            PostRoomMessageRequest {
                sender_name: Some("Mateo Herrera".into()),
                sender_color: Some(mat.avatar_color),
                kind: Some("chat".into()),
                body: "De una 🔥 también tengo hueco libre el miércoles a las 12:00 por si almorzamos juntos.".into(),
            },
        )?;

        // Seed realistic past study sessions across the last 28 days so the heatmap & streak look authentic
        let existing_sessions = self.list_study_sessions()?;
        if existing_sessions.len() <= 3 {
            let conn = self.lock()?;
            let past_samples: &[(i64, &str, i32, &str)] = &[
                (1, "Cálculo Diferencial", 50, "pomodoro"),
                (2, "Estructuras de Datos", 75, "deep_work"),
                (3, "Física Mecánica", 45, "pomodoro"),
                (4, "Álgebra Lineal", 50, "pomodoro"),
                (6, "Cálculo Diferencial", 100, "deep_work"),
                (8, "Arquitectura de Computadores", 50, "pomodoro"),
                (9, "Estructuras de Datos", 60, "deep_work"),
                (11, "Cálculo Diferencial", 25, "pomodoro"),
                (13, "Física Mecánica", 50, "pomodoro"),
                (15, "Álgebra Lineal", 75, "deep_work"),
                (18, "Estructuras de Datos", 50, "pomodoro"),
                (21, "Cálculo Diferencial", 90, "deep_work"),
                (24, "Arquitectura de Computadores", 40, "pomodoro"),
            ];
            for (days_ago, cname, mins, mode) in past_samples {
                let dt = (Utc::now() - Duration::days(*days_ago)).to_rfc3339();
                conn.execute(
                    r#"INSERT INTO study_sessions (id, owner_user_id, course_id, course_name, mode, duration_minutes, notes, completed_at)
                       VALUES (?1, ?2, NULL, ?3, ?4, ?5, 'Sesión registrada', ?6)"#,
                    params![Uuid::new_v4().to_string(), self.user_id, cname, mode, mins, dt],
                )?;
            }
        }

        Ok(())
    }
}

fn compute_live_remaining(state: &str, started_at: Option<&str>, stored_rem: i32) -> i32 {
    if state == "idle" {
        return stored_rem.max(0);
    }
    let Some(ts) = started_at else {
        return stored_rem.max(0);
    };
    let Ok(started) = chrono::DateTime::parse_from_rfc3339(ts) else {
        return stored_rem.max(0);
    };
    let elapsed = (Utc::now() - started.with_timezone(&Utc)).num_seconds() as i32;
    (stored_rem - elapsed.max(0)).max(0)
}
