use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;

use crate::error::AppResult;
use crate::models::{
    CatalogMeta, CatalogSearchResponse, Course, EnrollCatalogBatchRequest, EnrollCatalogRequest,
};

use super::auth_routes::ScopedDb;
use super::AppState;

#[derive(Deserialize)]
pub struct CatalogQuery {
    pub q: Option<String>,
    pub career_code: Option<String>,
    pub acad_org_code: Option<String>,
    pub open_only: Option<bool>,
    pub min_credits: Option<f64>,
    pub max_credits: Option<f64>,
    pub page: Option<usize>,
    pub page_size: Option<usize>,
}

pub async fn get_catalog_meta(State(st): State<AppState>) -> AppResult<Json<CatalogMeta>> {
    Ok(Json(st.db.get_catalog_meta()?))
}

pub async fn search_catalog(
    ScopedDb(db): ScopedDb,
    Query(q): Query<CatalogQuery>,
) -> AppResult<Json<CatalogSearchResponse>> {
    let res = db.search_catalog(
        q.q.as_deref(),
        q.career_code.as_deref(),
        q.acad_org_code.as_deref(),
        q.open_only.unwrap_or(false),
        q.min_credits,
        q.max_credits,
        q.page.unwrap_or(1),
        q.page_size.unwrap_or(36),
    )?;
    Ok(Json(res))
}

pub async fn enroll_catalog_course(
    ScopedDb(db): ScopedDb,
    Json(req): Json<EnrollCatalogRequest>,
) -> AppResult<(StatusCode, Json<Course>)> {
    Ok((StatusCode::CREATED, Json(db.enroll_from_catalog(req)?)))
}

pub async fn enroll_catalog_batch(
    ScopedDb(db): ScopedDb,
    Json(req): Json<EnrollCatalogBatchRequest>,
) -> AppResult<(StatusCode, Json<Vec<Course>>)> {
    let mut enrolled = Vec::new();
    for cid in req.catalog_ids {
        let c = db.enroll_from_catalog(EnrollCatalogRequest {
            catalog_id: cid,
            professor: None,
            room: None,
            target_grade: None,
            max_absences: None,
        })?;
        enrolled.push(c);
    }
    Ok((StatusCode::CREATED, Json(enrolled)))
}
