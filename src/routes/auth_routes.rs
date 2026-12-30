use axum::{
    extract::{FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

use crate::db::Database;
use crate::error::AppResult;
use crate::models::{
    AuthStatusResponse, AuthUser, ChangePasswordRequest, LoginRequest, PublicScheduleResponse,
    PublicUserCard, RegisterRequest,
};

use super::AppState;

const SESSION_COOKIE: &str = "ateneo_session";

pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let t = tok.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let kv = part.trim();
            if let Some(val) = kv.strip_prefix(&format!("{SESSION_COOKIE}=")) {
                let v = val.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// Automatically scopes `Database` to the authenticated session user (if logged in),
/// or falls back to the `"default"` local workspace for unauthenticated/legacy clients.
pub struct ScopedDb(pub Database);

impl FromRequestParts<AppState> for ScopedDb {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(tok) = extract_session_token(&parts.headers) {
            if let Ok(Some(user)) = state.db.resolve_session(&tok) {
                return Ok(ScopedDb(state.db.for_user(user.id)));
            }
        }
        Ok(ScopedDb(state.db.clone()))
    }
}

pub struct CurrentSession {
    pub db: Database,
    pub user: Option<AuthUser>,
    pub token: Option<String>,
}

impl FromRequestParts<AppState> for CurrentSession {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_session_token(&parts.headers);
        let user = token
            .as_deref()
            .and_then(|t| state.db.resolve_session(t).ok().flatten());
        let db = match &user {
            Some(u) => state.db.for_user(u.id.clone()),
            None => state.db.clone(),
        };
        Ok(CurrentSession { db, user, token })
    }
}

fn build_session_cookie(token: &str) -> HeaderValue {
    let cookie = format!("{SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000");
    HeaderValue::from_str(&cookie)
        .unwrap_or_else(|_| HeaderValue::from_static("ateneo_session=; Path=/; Max-Age=0"))
}

fn build_clear_cookie() -> HeaderValue {
    HeaderValue::from_static("ateneo_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

// -----------------------------------------------------------------------------
// Auth Route Handlers
// -----------------------------------------------------------------------------

pub async fn auth_me(
    State(st): State<AppState>,
    session: CurrentSession,
) -> AppResult<Json<AuthStatusResponse>> {
    Ok(Json(st.db.auth_status(session.user)?))
}

pub async fn auth_register(
    State(st): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> AppResult<Response> {
    let resp = st.db.register_user(req)?;
    let cookie = build_session_cookie(&resp.token);
    let mut http_resp = (StatusCode::CREATED, Json(resp)).into_response();
    http_resp.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(http_resp)
}

pub async fn auth_login(
    State(st): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> AppResult<Response> {
    let resp = st.db.login_user(req)?;
    let cookie = build_session_cookie(&resp.token);
    let mut http_resp = (StatusCode::OK, Json(resp)).into_response();
    http_resp.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(http_resp)
}

pub async fn auth_logout(
    State(st): State<AppState>,
    session: CurrentSession,
) -> AppResult<Response> {
    if let Some(tok) = session.token {
        let _ = st.db.delete_session(&tok);
    }
    let mut http_resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    http_resp
        .headers_mut()
        .insert(header::SET_COOKIE, build_clear_cookie());
    Ok(http_resp)
}

pub async fn auth_change_password(
    session: CurrentSession,
    Json(req): Json<ChangePasswordRequest>,
) -> AppResult<Json<serde_json::Value>> {
    session.db.change_password(req)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct UserSearchQuery {
    pub q: Option<String>,
}

pub async fn search_users(
    ScopedDb(db): ScopedDb,
    Query(q): Query<UserSearchQuery>,
) -> AppResult<Json<Vec<PublicUserCard>>> {
    Ok(Json(db.search_registered_users(q.q.as_deref().unwrap_or(""))?))
}

pub async fn get_public_schedule(
    State(st): State<AppState>,
    Path(code): Path<String>,
) -> AppResult<Json<PublicScheduleResponse>> {
    Ok(Json(st.db.get_public_schedule_by_code(&code)?))
}
