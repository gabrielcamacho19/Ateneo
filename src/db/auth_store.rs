use chrono::{Duration, Utc};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::auth::{generate_hex_bytes, hash_password, validate_password, validate_username, verify_password};
use crate::error::{AppError, AppResult};
use crate::models::{
    pick_course_color, AssignmentParticipant, AuthSessionResponse, AuthStatusResponse, AuthUser,
    ChangePasswordRequest, CreateEventRequest, CreateFriendAssignmentRequest,
    CreateFriendCircleRequest, CreateScheduleBlockRequest, FriendAssignment, FriendCircle,
    FriendScheduleBlock, LoginRequest, PublicScheduleResponse, PublicUserCard, RegisterRequest,
    RespondAssignmentRequest, UpdateFriendCircleRequest,
};
use crate::social::{compute_social_match, next_date_for_weekday};

use super::{generate_token, Database};

impl Database {
    // =========================================================================
    // Authentication (Register, Login, Session Resolution, Password Change)
    // =========================================================================

    pub fn auth_status(&self, current_user: Option<AuthUser>) -> AppResult<AuthStatusResponse> {
        let conn = self.lock()?;
        let user_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        let default_blocks: i64 = conn.query_row(
            r#"SELECT COUNT(*) FROM schedule_blocks sb
               JOIN semesters s ON s.id = sb.semester_id
               WHERE s.owner_user_id = 'default'"#,
            [],
            |r| r.get(0),
        )?;
        let mut stmt = conn.prepare(
            "SELECT username FROM users ORDER BY created_at DESC LIMIT 10",
        )?;
        let registered_usernames = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(AuthStatusResponse {
            authenticated: current_user.is_some(),
            user: current_user,
            has_accounts: user_count > 0,
            has_local_default_data: default_blocks > 0,
            registered_usernames,
        })
    }

    pub fn register_user(&self, req: RegisterRequest) -> AppResult<AuthSessionResponse> {
        let username = validate_username(&req.username).map_err(AppError::BadRequest)?;
        validate_password(&req.password).map_err(AppError::BadRequest)?;
        let username_lower = username.to_lowercase();

        let display_name = req
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&username)
            .to_string();
        let university = req
            .university
            .unwrap_or_else(|| "Pontificia Universidad Javeriana".into())
            .trim()
            .to_string();
        let major = req
            .major
            .unwrap_or_else(|| "Ingeniería".into())
            .trim()
            .to_string();
        let avatar_color = pick_course_color(&display_name);
        let friend_code = format!("ATENEO-{}", generate_token(4).to_uppercase());
        let (salt, hash) = hash_password(&req.password);

        let user_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let claim_local = req.claim_local_data.unwrap_or(false);

        {
            let conn = self.lock()?;
            let existing: Option<String> = conn
                .query_row(
                    "SELECT id FROM users WHERE username_lower = ?1",
                    params![username_lower],
                    |r| r.get(0),
                )
                .optional()?;
            if existing.is_some() {
                return Err(AppError::Conflict(format!(
                    "El usuario @{username} ya está registrado. Elige otro nombre o inicia sesión."
                )));
            }

            let existing_users: i64 =
                conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;

            conn.execute(
                r#"INSERT INTO users
                   (id, username, username_lower, display_name, university, major, avatar_color, friend_code, schedule_visibility, password_salt, password_hash, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'friends', ?9, ?10, ?11)"#,
                params![
                    user_id,
                    username,
                    username_lower,
                    display_name,
                    university,
                    major,
                    avatar_color,
                    friend_code,
                    salt,
                    hash,
                    now
                ],
            )?;

            conn.execute(
                r#"INSERT INTO user_profiles
                   (user_id, name, friend_code, university, major, avatar_color, status, status_message, weekly_goal_minutes, schedule_visibility, social_seeded)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'disponible', 'Listo para el semestre', 300, 'friends', 1)"#,
                params![
                    user_id,
                    display_name,
                    friend_code,
                    university,
                    major,
                    avatar_color
                ],
            )?;

            // If first registered user opts to keep the pre-existing local data, transfer ownership cleanly
            if claim_local && existing_users == 0 {
                conn.execute("UPDATE semesters SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE friends SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE friend_circles SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE friend_assignments SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE study_groups SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE study_rooms SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE study_sessions SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE notes SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE flashcards SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE voice_captures SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
                conn.execute("UPDATE notifications SET owner_user_id = ?1 WHERE owner_user_id = 'default'", params![user_id])?;
            }
        }

        // Ensure user has at least one active semester immediately
        let user_db = self.for_user(user_id.clone());
        let _ = user_db.get_active_semester()?;

        let token = self.create_session(&user_id)?;
        let user = self.get_auth_user_by_id(&user_id)?;
        Ok(AuthSessionResponse { user, token })
    }

    pub fn login_user(&self, req: LoginRequest) -> AppResult<AuthSessionResponse> {
        let username_lower = req.username.trim().trim_start_matches('@').to_lowercase();
        if username_lower.is_empty() || req.password.is_empty() {
            return Err(AppError::BadRequest(
                "Ingresa tu usuario y contraseña.".into(),
            ));
        }

        let (user_id, salt, hash): (String, String, String) = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT id, password_salt, password_hash FROM users WHERE username_lower = ?1",
                params![username_lower],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::Unauthorized("Usuario o contraseña incorrectos.".into()))?
        };

        if !verify_password(&req.password, &salt, &hash) {
            return Err(AppError::Unauthorized(
                "Usuario o contraseña incorrectos.".into(),
            ));
        }

        let token = self.create_session(&user_id)?;
        let user = self.get_auth_user_by_id(&user_id)?;
        Ok(AuthSessionResponse { user, token })
    }

    pub fn create_session(&self, user_id: &str) -> AppResult<String> {
        let token = generate_hex_bytes(32);
        let now = Utc::now();
        let expires = (now + Duration::days(30)).to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, user_id, now.to_rfc3339(), expires],
        )?;
        Ok(token)
    }

    pub fn delete_session(&self, token: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM sessions WHERE token = ?1", params![token])?;
        Ok(())
    }

    pub fn resolve_session(&self, token: &str) -> AppResult<Option<AuthUser>> {
        let now = Utc::now().to_rfc3339();
        let user_id: Option<String> = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT user_id FROM sessions WHERE token = ?1 AND expires_at > ?2",
                params![token, now],
                |r| r.get(0),
            )
            .optional()?
        };
        match user_id {
            Some(uid) => Ok(self.get_auth_user_by_id(&uid).ok()),
            None => Ok(None),
        }
    }

    pub fn get_auth_user_by_id(&self, id: &str) -> AppResult<AuthUser> {
        let conn = self.lock()?;
        conn.query_row(
            r#"SELECT id, username, display_name, university, major, avatar_color, friend_code, schedule_visibility, created_at
               FROM users WHERE id = ?1"#,
            params![id],
            |r| {
                Ok(AuthUser {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    university: r.get(3)?,
                    major: r.get(4)?,
                    avatar_color: r.get(5)?,
                    friend_code: r.get(6)?,
                    schedule_visibility: r.get(7)?,
                    created_at: r.get(8)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("Usuario {id}")))
    }

    pub fn change_password(&self, req: ChangePasswordRequest) -> AppResult<()> {
        if self.user_id == "default" {
            return Err(AppError::Unauthorized(
                "Debes iniciar sesión con tu cuenta para cambiar la contraseña.".into(),
            ));
        }
        validate_password(&req.new_password).map_err(AppError::BadRequest)?;
        let (salt, hash): (String, String) = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT password_salt, password_hash FROM users WHERE id = ?1",
                params![self.user_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound("Usuario no encontrado".into()))?
        };
        if !verify_password(&req.current_password, &salt, &hash) {
            return Err(AppError::Unauthorized(
                "La contraseña actual es incorrecta.".into(),
            ));
        }
        let (new_salt, new_hash) = hash_password(&req.new_password);
        let conn = self.lock()?;
        conn.execute(
            "UPDATE users SET password_salt = ?1, password_hash = ?2 WHERE id = ?3",
            params![new_salt, new_hash, self.user_id],
        )?;
        Ok(())
    }

    // =========================================================================
    // User Directory Search, Live User Friend Connection & Public Schedule
    // =========================================================================

    pub fn search_registered_users(&self, query: &str) -> AppResult<Vec<PublicUserCard>> {
        let q = query.trim().trim_start_matches('@').to_lowercase();
        let existing_linked: Vec<String> = {
            let conn = self.lock()?;
            let mut stmt = conn.prepare(
                "SELECT linked_user_id FROM friends WHERE owner_user_id = ?1 AND linked_user_id IS NOT NULL",
            )?;
            let rows = stmt
                .query_map(params![self.user_id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let raw_users: Vec<(String, String, String, String, String, String, String, String, String, String)> = {
            let conn = self.lock()?;
            let pattern = format!("%{q}%");
            let mut stmt = conn.prepare(
                r#"SELECT u.id, u.username, u.display_name, u.university, u.major, u.avatar_color,
                          u.friend_code, u.schedule_visibility,
                          COALESCE(p.status, 'disponible'), COALESCE(p.status_message, '')
                   FROM users u
                   LEFT JOIN user_profiles p ON p.user_id = u.id
                   WHERE u.id != ?1
                     AND (?2 = '' OR LOWER(u.username) LIKE ?3 OR LOWER(u.display_name) LIKE ?3 OR LOWER(u.friend_code) LIKE ?3 OR LOWER(u.major) LIKE ?3)
                   ORDER BY u.display_name ASC
                   LIMIT 25"#,
            )?;
            let rows = stmt
                .query_map(params![self.user_id, q, pattern], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut cards = Vec::with_capacity(raw_users.len());
        for (id, username, display_name, university, major, avatar_color, friend_code, vis, status, status_message) in raw_users {
            let other_db = self.for_user(id.clone());
            let blocks_count = if vis == "private" {
                0
            } else {
                other_db.list_schedule_blocks(None).map(|v| v.len()).unwrap_or(0)
            };
            cards.push(PublicUserCard {
                already_friend: existing_linked.iter().any(|x| x == &id),
                id,
                username,
                display_name,
                university,
                major,
                avatar_color,
                friend_code,
                schedule_visibility: vis,
                status,
                status_message,
                blocks_count,
            });
        }
        Ok(cards)
    }

    pub fn connect_registered_user_as_friend(&self, identifier: &str) -> AppResult<crate::models::Friend> {
        let needle = identifier.trim().trim_start_matches('@').to_lowercase();
        if needle.is_empty() {
            return Err(AppError::BadRequest("Indica un @usuario o código ATENEO.".into()));
        }

        let target: AuthUser = {
            let conn = self.lock()?;
            conn.query_row(
                r#"SELECT id, username, display_name, university, major, avatar_color, friend_code, schedule_visibility, created_at
                   FROM users
                   WHERE id = ?1 OR username_lower = ?2 OR LOWER(friend_code) = ?2"#,
                params![identifier.trim(), needle],
                |r| {
                    Ok(AuthUser {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        display_name: r.get(2)?,
                        university: r.get(3)?,
                        major: r.get(4)?,
                        avatar_color: r.get(5)?,
                        friend_code: r.get(6)?,
                        schedule_visibility: r.get(7)?,
                        created_at: r.get(8)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| {
                AppError::NotFound(format!(
                    "No se encontró ninguna cuenta registrada con '{identifier}'."
                ))
            })?
        };

        if target.id == self.user_id {
            return Err(AppError::BadRequest(
                "No puedes agregarte a ti mismo como amigo.".into(),
            ));
        }

        // Check if already connected
        let existing_id: Option<String> = {
            let conn = self.lock()?;
            conn.query_row(
                "SELECT id FROM friends WHERE owner_user_id = ?1 AND linked_user_id = ?2",
                params![self.user_id, target.id],
                |r| r.get(0),
            )
            .optional()?
        };

        let fid = if let Some(eid) = existing_id {
            eid
        } else {
            let new_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO friends
                   (id, owner_user_id, linked_user_id, name, friend_code, university, major, avatar_color, status, status_message,
                    weekly_study_minutes, streak_days, is_favorite, notes, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'disponible', '', 0, 0, 1, ?9, ?10)"#,
                params![
                    new_id,
                    self.user_id,
                    target.id,
                    target.display_name,
                    target.friend_code,
                    target.university,
                    target.major,
                    target.avatar_color,
                    format!("Cuenta vinculada @{} (horario sincronizado en vivo)", target.username),
                    now
                ],
            )?;
            new_id
        };

        // Also reciprocate if current user is a real registered account so both friends can view each other
        if self.user_id != "default" {
            if let Ok(me) = self.get_auth_user_by_id(&self.user_id) {
                let conn = self.lock()?;
                let reverse_exists: Option<String> = conn
                    .query_row(
                        "SELECT id FROM friends WHERE owner_user_id = ?1 AND linked_user_id = ?2",
                        params![target.id, me.id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if reverse_exists.is_none() {
                    let rev_id = Uuid::new_v4().to_string();
                    let now = Utc::now().to_rfc3339();
                    let _ = conn.execute(
                        r#"INSERT INTO friends
                           (id, owner_user_id, linked_user_id, name, friend_code, university, major, avatar_color, status, status_message,
                            weekly_study_minutes, streak_days, is_favorite, notes, created_at)
                           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'disponible', '', 0, 0, 0, ?9, ?10)"#,
                        params![
                            rev_id,
                            target.id,
                            me.id,
                            me.display_name,
                            me.friend_code,
                            me.university,
                            me.major,
                            me.avatar_color,
                            format!("Conectado contigo (@{})", me.username),
                            now
                        ],
                    );
                }
            }
        }

        self.get_friend(&fid)
    }

    pub fn get_public_schedule_by_code(&self, code_or_username: &str) -> AppResult<PublicScheduleResponse> {
        let needle = code_or_username.trim().trim_start_matches('@').to_lowercase();
        let target_user_id: String = {
            let conn = self.lock()?;
            // First look in users table
            let found_user: Option<String> = conn
                .query_row(
                    "SELECT id FROM users WHERE username_lower = ?1 OR LOWER(friend_code) = ?1",
                    params![needle],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(uid) = found_user {
                uid
            } else {
                // Fallback to user_profiles (e.g. 'default' workspace)
                conn.query_row(
                    "SELECT user_id FROM user_profiles WHERE LOWER(friend_code) = ?1",
                    params![needle],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| AppError::NotFound(format!("Horario público '{code_or_username}' no encontrado")))?
            }
        };

        let target_db = self.for_user(target_user_id.clone());
        let profile = target_db.get_profile()?;
        if profile.schedule_visibility == "private" {
            return Err(AppError::Unauthorized(
                "Este usuario tiene configurado su horario como privado.".into(),
            ));
        }

        let sem = target_db.get_active_semester()?;
        let raw_blocks = target_db.list_schedule_blocks(Some(&sem.id))?;
        let friend_blocks: Vec<FriendScheduleBlock> = raw_blocks
            .iter()
            .map(|b| {
                let busy_only = profile.schedule_visibility == "busy_only";
                FriendScheduleBlock {
                    id: b.id.clone(),
                    friend_id: target_user_id.clone(),
                    title: if busy_only { "Ocupado".into() } else { b.title.clone() },
                    course_code: if busy_only { String::new() } else { b.course_code.clone() },
                    day_of_week: b.day_of_week,
                    start_time: b.start_time.clone(),
                    end_time: b.end_time.clone(),
                    room: if busy_only { String::new() } else { b.room.clone() },
                    color: if busy_only { "#847E73".into() } else { b.color.clone() },
                }
            })
            .collect();

        // Compute this user's own free windows (huecos)
        let match_res = compute_social_match(&profile.name, &raw_blocks, &[], &[], 45, false);

        Ok(PublicScheduleResponse {
            user: PublicUserCard {
                id: target_user_id,
                username: profile.username.unwrap_or_else(|| profile.friend_code.clone()),
                display_name: profile.name,
                university: profile.university,
                major: profile.major,
                avatar_color: profile.avatar_color,
                friend_code: profile.friend_code,
                schedule_visibility: profile.schedule_visibility,
                status: profile.status,
                status_message: profile.status_message,
                blocks_count: friend_blocks.len(),
                already_friend: false,
            },
            semester_name: sem.name,
            blocks: friend_blocks,
            free_slots: match_res.common_free_slots,
        })
    }

    // =========================================================================
    // Friend Circles ("Grupos de Amigos" for Group Huecos Matching)
    // =========================================================================

    pub fn list_friend_circles(&self) -> AppResult<Vec<FriendCircle>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, name, description, color, friend_ids_json, created_at
               FROM friend_circles WHERE owner_user_id = ?1 ORDER BY created_at DESC"#,
        )?;
        let rows = stmt
            .query_map(params![self.user_id], |r| {
                let fjson: String = r.get(4)?;
                Ok(FriendCircle {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    color: r.get(3)?,
                    friend_ids: serde_json::from_str(&fjson).unwrap_or_default(),
                    created_at: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_friend_circle(&self, req: CreateFriendCircleRequest) -> AppResult<FriendCircle> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::BadRequest(
                "El nombre del grupo de amigos es obligatorio.".into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| pick_course_color(&name));
        let desc = req.description.unwrap_or_default().trim().to_string();
        let fjson = serde_json::to_string(&req.friend_ids).unwrap_or_else(|_| "[]".into());

        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO friend_circles (id, owner_user_id, name, description, color, friend_ids_json, created_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#,
            params![id, self.user_id, name, desc, color, fjson, now],
        )?;
        Ok(FriendCircle {
            id,
            name,
            description: desc,
            color,
            friend_ids: req.friend_ids,
            created_at: now,
        })
    }

    pub fn update_friend_circle(
        &self,
        id: &str,
        req: UpdateFriendCircleRequest,
    ) -> AppResult<FriendCircle> {
        let mut circle = self
            .list_friend_circles()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Grupo de amigos {id}")))?;
        if let Some(v) = req.name {
            if !v.trim().is_empty() {
                circle.name = v.trim().to_string();
            }
        }
        if let Some(v) = req.description {
            circle.description = v.trim().to_string();
        }
        if let Some(v) = req.color {
            if !v.trim().is_empty() {
                circle.color = v;
            }
        }
        if let Some(v) = req.friend_ids {
            circle.friend_ids = v;
        }
        let fjson = serde_json::to_string(&circle.friend_ids).unwrap_or_else(|_| "[]".into());
        let conn = self.lock()?;
        conn.execute(
            "UPDATE friend_circles SET name=?1, description=?2, color=?3, friend_ids_json=?4 WHERE id=?5 AND owner_user_id=?6",
            params![circle.name, circle.description, circle.color, fjson, id, self.user_id],
        )?;
        Ok(circle)
    }

    pub fn delete_friend_circle(&self, id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        let affected = conn.execute(
            "DELETE FROM friend_circles WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        if affected == 0 {
            return Err(AppError::NotFound(format!("Grupo de amigos {id}")));
        }
        Ok(())
    }

    // =========================================================================
    // Friend Schedule Assignments ("Asignaciones con Amigos": Socializar / Trabajo)
    // =========================================================================

    pub fn list_friend_assignments(&self) -> AppResult<Vec<FriendAssignment>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            r#"SELECT id, owner_user_id, creator_name, title, purpose, day_of_week, event_date,
                      start_time, end_time, location, notes, recurrence, friend_ids_json,
                      participant_user_ids_json, participants_json, add_to_schedule, event_id,
                      schedule_block_id, color, created_at
               FROM friend_assignments
               ORDER BY event_date ASC, start_time ASC"#,
        )?;
        let rows = stmt
            .query_map([], |r| {
                let owner: String = r.get(1)?;
                let fjson: String = r.get(12)?;
                let ujson: String = r.get(13)?;
                let pjson: String = r.get(14)?;
                let part_uids: Vec<String> = serde_json::from_str(&ujson).unwrap_or_default();
                let is_owner = owner == self.user_id;
                let is_invited = !is_owner && part_uids.iter().any(|u| u == &self.user_id);
                Ok((
                    is_owner || is_invited,
                    FriendAssignment {
                        id: r.get(0)?,
                        owner_user_id: owner,
                        creator_name: r.get(2)?,
                        title: r.get(3)?,
                        purpose: r.get(4)?,
                        day_of_week: r.get::<_, i32>(5)? as u8,
                        event_date: r.get(6)?,
                        start_time: r.get(7)?,
                        end_time: r.get(8)?,
                        location: r.get(9)?,
                        notes: r.get(10)?,
                        recurrence: r.get(11)?,
                        friend_ids: serde_json::from_str(&fjson).unwrap_or_default(),
                        participants: serde_json::from_str(&pjson).unwrap_or_default(),
                        add_to_schedule: r.get::<_, i32>(15)? != 0,
                        event_id: r.get(16)?,
                        schedule_block_id: r.get(17)?,
                        color: r.get(18)?,
                        is_incoming: is_invited,
                        created_at: r.get(19)?,
                    },
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rows
            .into_iter()
            .filter_map(|(visible, item)| if visible { Some(item) } else { None })
            .collect())
    }

    pub fn create_friend_assignment(
        &self,
        req: CreateFriendAssignmentRequest,
    ) -> AppResult<(FriendAssignment, crate::models::AcademicEvent, Vec<String>)> {
        let title = req.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::BadRequest(
                "El título de la asignación con amigos es obligatorio.".into(),
            ));
        }

        let profile = self.get_profile()?;
        let prefs = self.get_notification_prefs()?;
        let tz: chrono_tz::Tz = prefs.timezone.parse().unwrap_or(chrono_tz::America::Bogota);
        let today = Utc::now().with_timezone(&tz).date_naive();

        let purpose = match req.purpose.as_deref().unwrap_or("socializar") {
            "trabajo" => "trabajo".to_string(),
            "estudio" => "estudio".to_string(),
            _ => "socializar".to_string(),
        };
        let recurrence = if req.recurrence.as_deref() == Some("weekly") {
            "weekly".to_string()
        } else {
            "once".to_string()
        };

        let (day_of_week, event_date) = match req.event_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(dstr) => {
                let wd = chrono::NaiveDate::parse_from_str(dstr, "%Y-%m-%d")
                    .map(|d| chrono::Datelike::weekday(&d).number_from_monday() as u8)
                    .unwrap_or_else(|_| req.day_of_week.unwrap_or(1).clamp(1, 7));
                (wd, dstr.to_string())
            }
            None => {
                let wd = req.day_of_week.unwrap_or(1).clamp(1, 7);
                let dt = next_date_for_weekday(today, wd).format("%Y-%m-%d").to_string();
                (wd, dt)
            }
        };

        let all_friends = self.list_friends()?;
        let selected_friends: Vec<_> = all_friends
            .into_iter()
            .filter(|f| req.friend_ids.iter().any(|id| id == &f.id))
            .collect();

        let mut participants = vec![AssignmentParticipant {
            name: profile.name.clone(),
            friend_id: None,
            user_id: Some(self.user_id.clone()),
            avatar_color: profile.avatar_color.clone(),
            status: "confirmado".into(),
        }];
        let mut participant_user_ids = Vec::new();
        let mut participant_names = Vec::new();

        for f in &selected_friends {
            participant_names.push(f.name.clone());
            if let Some(ref uid) = f.linked_user_id {
                participant_user_ids.push(uid.clone());
            }
            participants.push(AssignmentParticipant {
                name: f.name.clone(),
                friend_id: Some(f.id.clone()),
                user_id: f.linked_user_id.clone(),
                avatar_color: f.avatar_color.clone(),
                status: "pendiente".into(),
            });
        }

        let default_color = match purpose.as_str() {
            "trabajo" => "#1E4D6B",
            "estudio" => "#9A6B2F",
            _ => "#2D6A4F",
        };
        let color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| default_color.to_string());
        let location = req
            .location
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if purpose == "socializar" {
                    "Cafetería / Campus".into()
                } else {
                    "Biblioteca · Sala Grupal".into()
                }
            });
        let notes = req.notes.unwrap_or_default().trim().to_string();
        let add_to_schedule = req.add_to_schedule.unwrap_or(true);

        let purpose_label = match purpose.as_str() {
            "trabajo" => "Trabajo en grupo",
            "estudio" => "Estudio conjunto",
            _ => "Socializar",
        };
        let mut desc = format!("{purpose_label} con amigos");
        if !participant_names.is_empty() {
            desc.push_str(&format!(": {}.", participant_names.join(", ")));
        }
        if !notes.is_empty() {
            desc.push_str(&format!("\n{notes}"));
        }

        // 1. Create calendar AcademicEvent so it shows in Agenda, Hoy, Notifications & .ics
        let rrule = if recurrence == "weekly" {
            Some(format!(
                "FREQ=WEEKLY;BYDAY={}",
                crate::models::weekday_ical_byday(day_of_week)
            ))
        } else {
            None
        };
        let ev = self.create_event(CreateEventRequest {
            semester_id: None,
            course_id: None,
            title: title.clone(),
            course_name: Some(purpose_label.into()),
            category: Some("reunion".into()),
            event_date: event_date.clone(),
            start_time: req.start_time.clone(),
            end_time: req.end_time.clone(),
            location: Some(location.clone()),
            description: Some(desc.clone()),
            priority: Some(if purpose == "trabajo" { "alta".into() } else { "media".into() }),
            recurrence_rule: rrule,
            reminder_minutes: Some(vec![60, 15]),
            weight_percent: None,
            source: Some("social".into()),
            original_transcript: None,
            audio_url: None,
            color: Some(color.clone()),
        })?;

        // 2. Optionally add directly to the weekly schedule grid so it blocks that slot visually
        let schedule_block_id = if add_to_schedule {
            let block_type = match purpose.as_str() {
                "trabajo" => "trabajo",
                "estudio" => "estudio",
                _ => "social",
            };
            let blk = self.create_schedule_block_without_course(CreateScheduleBlockRequest {
                semester_id: None,
                course_id: None,
                title: title.clone(),
                course_code: Some(purpose_label.to_uppercase()),
                day_of_week,
                start_time: req.start_time.clone(),
                end_time: req.end_time.clone(),
                room: Some(location.clone()),
                professor: Some(if participant_names.is_empty() {
                    "Con amigos".into()
                } else {
                    format!("Con: {}", participant_names.join(", "))
                }),
                block_type: Some(block_type.into()),
                color: Some(color.clone()),
                notes: Some(notes.clone()),
            })?;
            Some(blk.id)
        } else {
            None
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let fjson = serde_json::to_string(&req.friend_ids).unwrap_or_else(|_| "[]".into());
        let ujson = serde_json::to_string(&participant_user_ids).unwrap_or_else(|_| "[]".into());
        let pjson = serde_json::to_string(&participants).unwrap_or_else(|_| "[]".into());

        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO friend_assignments
                   (id, owner_user_id, creator_name, title, purpose, day_of_week, event_date,
                    start_time, end_time, location, notes, recurrence, friend_ids_json,
                    participant_user_ids_json, participants_json, add_to_schedule, event_id,
                    schedule_block_id, color, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)"#,
                params![
                    id,
                    self.user_id,
                    profile.name,
                    title,
                    purpose,
                    day_of_week as i32,
                    event_date,
                    req.start_time,
                    req.end_time,
                    location,
                    notes,
                    recurrence,
                    fjson,
                    ujson,
                    pjson,
                    add_to_schedule as i32,
                    ev.id,
                    schedule_block_id,
                    color,
                    now
                ],
            )?;
        }

        // Notify linked Ateneo users about the invitation!
        for uid in &participant_user_ids {
            let target_db = self.for_user(uid.clone());
            let _ = target_db.insert_notification_if_new(
                &format!("assign:{id}:{uid}"),
                "system",
                &format!("{} te asignó un horario: {}", profile.name, title),
                &format!("{purpose_label} · {event_date} · {}–{} · {location}", req.start_time, req.end_time),
                &format!("{event_date} {}", req.start_time),
                0,
                Some(&id),
            );
        }

        let assignment = FriendAssignment {
            id,
            owner_user_id: self.user_id.clone(),
            creator_name: profile.name,
            title,
            purpose,
            day_of_week,
            event_date,
            start_time: req.start_time,
            end_time: req.end_time,
            location,
            notes,
            recurrence,
            friend_ids: req.friend_ids,
            participants,
            add_to_schedule,
            event_id: Some(ev.id.clone()),
            schedule_block_id,
            color,
            is_incoming: false,
            created_at: now,
        };

        Ok((assignment, ev, participant_names))
    }

    pub fn respond_friend_assignment(
        &self,
        id: &str,
        req: RespondAssignmentRequest,
    ) -> AppResult<FriendAssignment> {
        let mut assignment = self
            .list_friend_assignments()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Asignación {id}")))?;

        let new_status = match req.status.as_str() {
            "confirmado" => "confirmado".to_string(),
            "rechazado" => "rechazado".to_string(),
            _ => "pendiente".to_string(),
        };

        let mut updated_any = false;
        for p in &mut assignment.participants {
            if let Some(ref target_name) = req.participant_name {
                if p.name.eq_ignore_ascii_case(target_name.trim()) {
                    p.status = new_status.clone();
                    updated_any = true;
                }
            } else if p.user_id.as_deref() == Some(self.user_id.as_str()) {
                p.status = new_status.clone();
                updated_any = true;
            }
        }
        if !updated_any {
            // Fallback: update first non-creator participant if owner toggles it
            if let Some(p) = assignment.participants.iter_mut().skip(1).next() {
                p.status = new_status.clone();
            }
        }

        let pjson = serde_json::to_string(&assignment.participants).unwrap_or_else(|_| "[]".into());
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE friend_assignments SET participants_json = ?1 WHERE id = ?2",
                params![pjson, id],
            )?;
        }

        // If an invited user confirms & requests adding to their own schedule, add it right away!
        if assignment.is_incoming && new_status == "confirmado" && req.add_to_my_schedule.unwrap_or(true) {
            let block_type = match assignment.purpose.as_str() {
                "trabajo" => "trabajo",
                "estudio" => "estudio",
                _ => "social",
            };
            let _ = self.create_schedule_block_without_course(CreateScheduleBlockRequest {
                semester_id: None,
                course_id: None,
                title: assignment.title.clone(),
                course_code: Some(assignment.purpose.to_uppercase()),
                day_of_week: assignment.day_of_week,
                start_time: assignment.start_time.clone(),
                end_time: assignment.end_time.clone(),
                room: Some(assignment.location.clone()),
                professor: Some(format!("Con: {}", assignment.creator_name)),
                block_type: Some(block_type.into()),
                color: Some(assignment.color.clone()),
                notes: Some(assignment.notes.clone()),
            });
            let _ = self.create_event(CreateEventRequest {
                semester_id: None,
                course_id: None,
                title: assignment.title.clone(),
                course_name: Some("Con amigos".into()),
                category: Some("reunion".into()),
                event_date: assignment.event_date.clone(),
                start_time: assignment.start_time.clone(),
                end_time: assignment.end_time.clone(),
                location: Some(assignment.location.clone()),
                description: Some(format!("Invitación de {}. {}", assignment.creator_name, assignment.notes)),
                priority: Some("media".into()),
                recurrence_rule: None,
                reminder_minutes: Some(vec![60, 15]),
                weight_percent: None,
                source: Some("social".into()),
                original_transcript: None,
                audio_url: None,
                color: Some(assignment.color.clone()),
            });
        }

        Ok(assignment)
    }

    pub fn delete_friend_assignment(&self, id: &str) -> AppResult<()> {
        let existing = self
            .list_friend_assignments()?
            .into_iter()
            .find(|a| a.id == id && a.owner_user_id == self.user_id)
            .ok_or_else(|| AppError::NotFound(format!("Asignación {id}")))?;

        if let Some(ref ev_id) = existing.event_id {
            let _ = self.delete_event(ev_id);
        }
        if let Some(ref blk_id) = existing.schedule_block_id {
            let _ = self.delete_schedule_block(blk_id);
        }

        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM friend_assignments WHERE id = ?1 AND owner_user_id = ?2",
            params![id, self.user_id],
        )?;
        Ok(())
    }

    /// Creates a schedule block on the active semester WITHOUT polluting the Courses/GPA list
    /// (ideal for social hangouts, group work sessions, and friend meetups).
    fn create_schedule_block_without_course(
        &self,
        req: CreateScheduleBlockRequest,
    ) -> AppResult<crate::models::ScheduleBlock> {
        let sem_id = match req.semester_id {
            Some(s) => s,
            None => self.get_active_semester()?.id,
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let color = req
            .color
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "#2D6A4F".into());
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT INTO schedule_blocks
               (id, semester_id, course_id, title, course_code, day_of_week, start_time, end_time, room, professor, block_type, color, notes, created_at)
               VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"#,
            params![
                id,
                sem_id,
                req.title.trim(),
                req.course_code.unwrap_or_default().trim(),
                req.day_of_week as i32,
                req.start_time.trim(),
                req.end_time.trim(),
                req.room.unwrap_or_default().trim(),
                req.professor.unwrap_or_default().trim(),
                req.block_type.unwrap_or_else(|| "social".into()),
                color,
                req.notes.unwrap_or_default(),
                now
            ],
        )?;
        Ok(crate::models::ScheduleBlock {
            id,
            semester_id: sem_id,
            course_id: None,
            title: req.title.trim().to_string(),
            course_code: String::new(),
            day_of_week: req.day_of_week,
            start_time: req.start_time,
            end_time: req.end_time,
            room: String::new(),
            professor: String::new(),
            block_type: "social".into(),
            color,
            notes: String::new(),
            created_at: now,
        })
    }
}
