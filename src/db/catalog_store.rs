use std::collections::HashSet;

use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::models::{
    pick_course_color, CatalogCourse, CatalogFacetCount, CatalogMeta, CatalogSearchResponse,
    Course, CreateCourseRequest, EnrollCatalogRequest,
};

use super::{normalize_key, Database};

const PUJ_CATALOG_JSON: &str = include_str!("../../assets/puj_catalog.json");

#[derive(Deserialize)]
struct RawPujFile {
    courses: Vec<RawPujCourse>,
}

#[derive(Deserialize)]
struct RawPujCourse {
    career_code: String,
    career: String,
    course_id: String,
    catalog_nbr: String,
    name: String,
    acad_org_code: String,
    acad_org: String,
    credits: f64,
    offer_nbr: String,
    is_open: bool,
}

impl Database {
    /// Loads the embedded official Pontificia Universidad Javeriana course catalog
    /// into SQLite inside a single transaction if the table is empty.
    pub fn ensure_puj_catalog_loaded(&self) -> AppResult<usize> {
        let existing: i64 = {
            let conn = self.lock()?;
            conn.query_row("SELECT COUNT(*) FROM catalog_courses", [], |r| r.get(0))?
        };
        if existing > 0 {
            return Ok(existing as usize);
        }

        let parsed: RawPujFile = serde_json::from_str(PUJ_CATALOG_JSON)
            .map_err(|e| AppError::Internal(format!("Error leyendo catálogo PUJ embebido: {e}")))?;

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                r#"INSERT OR REPLACE INTO catalog_courses
                   (id, university, career_code, career, course_id, catalog_nbr, name,
                    acad_org_code, acad_org, credits, offer_nbr, is_open, search_norm)
                   VALUES (?1, 'Pontificia Universidad Javeriana', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"#,
            )?;

            for c in &parsed.courses {
                let id = format!(
                    "puj:{}:{}:{}:{}:{}",
                    c.career_code, c.course_id, c.acad_org_code, c.catalog_nbr, c.offer_nbr
                );
                let search_norm = normalize_key(&format!(
                    "{} {} {} {} {}",
                    c.course_id, c.catalog_nbr, c.name, c.acad_org, c.acad_org_code
                ));
                stmt.execute(params![
                    id,
                    c.career_code,
                    c.career,
                    c.course_id,
                    c.catalog_nbr,
                    c.name,
                    c.acad_org_code,
                    c.acad_org,
                    c.credits,
                    c.offer_nbr,
                    c.is_open as i32,
                    search_norm,
                ])?;
            }
        }
        // Set friendly default university name on student_profile if still generic
        let _ = tx.execute(
            "UPDATE student_profile SET university = 'Pontificia Universidad Javeriana' WHERE id = 1 AND university IN ('', 'Universidad')",
            [],
        );
        tx.commit()?;
        Ok(parsed.courses.len())
    }

    pub fn get_catalog_meta(&self) -> AppResult<CatalogMeta> {
        self.ensure_puj_catalog_loaded()?;
        let conn = self.lock()?;

        let (total_courses, open_courses): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(CASE WHEN is_open = 1 THEN 1 ELSE 0 END), 0) FROM catalog_courses",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let mut cstmt = conn.prepare(
            r#"SELECT career_code, MIN(career), COUNT(*) AS cnt,
                      SUM(CASE WHEN is_open = 1 THEN 1 ELSE 0 END) AS open_cnt
               FROM catalog_courses
               GROUP BY career_code
               ORDER BY cnt DESC"#,
        )?;
        let careers: Vec<CatalogFacetCount> = cstmt
            .query_map([], |r| {
                Ok(CatalogFacetCount {
                    code: r.get(0)?,
                    name: r.get(1)?,
                    count: r.get::<_, i64>(2)? as usize,
                    open_count: r.get::<_, i64>(3)? as usize,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut ostmt = conn.prepare(
            r#"SELECT acad_org_code, MIN(acad_org) AS org_name, COUNT(*) AS cnt,
                      SUM(CASE WHEN is_open = 1 THEN 1 ELSE 0 END) AS open_cnt
               FROM catalog_courses
               GROUP BY acad_org_code
               ORDER BY org_name ASC"#,
        )?;
        let academic_orgs: Vec<CatalogFacetCount> = ostmt
            .query_map([], |r| {
                Ok(CatalogFacetCount {
                    code: r.get(0)?,
                    name: r.get(1)?,
                    count: r.get::<_, i64>(2)? as usize,
                    open_count: r.get::<_, i64>(3)? as usize,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(CatalogMeta {
            university: "Pontificia Universidad Javeriana".into(),
            source: "Catálogo oficial de cursos PUJ (csg.javeriana.edu.co)".into(),
            total_courses: total_courses as usize,
            open_courses: open_courses as usize,
            closed_courses: (total_courses - open_courses).max(0) as usize,
            careers,
            academic_orgs,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn search_catalog(
        &self,
        query: Option<&str>,
        career_code: Option<&str>,
        acad_org_code: Option<&str>,
        open_only: bool,
        min_credits: Option<f64>,
        max_credits: Option<f64>,
        page: usize,
        page_size: usize,
    ) -> AppResult<CatalogSearchResponse> {
        self.ensure_puj_catalog_loaded()?;

        let enrolled = self.list_courses(None)?;
        let enrolled_codes: HashSet<String> = enrolled
            .iter()
            .filter(|c| !c.code.trim().is_empty())
            .map(|c| normalize_key(&c.code))
            .collect();
        let enrolled_names: HashSet<String> = enrolled
            .iter()
            .map(|c| normalize_key(&c.name))
            .collect();

        let mut where_clauses: Vec<String> = Vec::new();
        let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();

        if open_only {
            where_clauses.push("is_open = 1".into());
        }
        if let Some(cc) = career_code.map(str::trim).filter(|s| !s.is_empty()) {
            where_clauses.push("career_code = ?".into());
            bind_values.push(rusqlite::types::Value::Text(cc.to_string()));
        }
        if let Some(org) = acad_org_code.map(str::trim).filter(|s| !s.is_empty()) {
            where_clauses.push("acad_org_code = ?".into());
            bind_values.push(rusqlite::types::Value::Text(org.to_string()));
        }
        if let Some(min_c) = min_credits {
            where_clauses.push("credits >= ?".into());
            bind_values.push(rusqlite::types::Value::Real(min_c));
        }
        if let Some(max_c) = max_credits {
            where_clauses.push("credits <= ?".into());
            bind_values.push(rusqlite::types::Value::Real(max_c));
        }

        let norm_q = query.map(normalize_key).unwrap_or_default();
        let tokens: Vec<String> = norm_q
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(String::from)
            .collect();
        for tok in &tokens {
            where_clauses.push("search_norm LIKE ?".into());
            bind_values.push(rusqlite::types::Value::Text(format!("%{tok}%")));
        }

        let where_sql = if where_clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_clauses.join(" AND "))
        };

        let page_sz = page_size.clamp(1, 100);
        let cur_page = page.max(1);
        let offset = (cur_page - 1) * page_sz;

        let conn = self.lock()?;

        let count_sql = format!("SELECT COUNT(*) FROM catalog_courses {where_sql}");
        let total_matches: i64 = conn.query_row(
            &count_sql,
            rusqlite::params_from_iter(bind_values.iter()),
            |r| r.get(0),
        )?;

        // Rank exact course_id or name prefix matches first when searching
        let mut query_binds = bind_values.clone();
        let order_sql = if !norm_q.is_empty() {
            query_binds.push(rusqlite::types::Value::Text(norm_q.clone()));
            query_binds.push(rusqlite::types::Value::Text(format!("{norm_q}%")));
            "ORDER BY CASE WHEN course_id = ? THEN 0 WHEN LOWER(name) LIKE ? THEN 1 ELSE 2 END, is_open DESC, career_code DESC, name ASC"
        } else {
            "ORDER BY is_open DESC, CASE career_code WHEN 'PREG' THEN 0 WHEN 'GRAD' THEN 1 ELSE 2 END, acad_org ASC, name ASC"
        };
        query_binds.push(rusqlite::types::Value::Integer(page_sz as i64));
        query_binds.push(rusqlite::types::Value::Integer(offset as i64));

        let data_sql = format!(
            r#"SELECT id, university, career_code, career, course_id, catalog_nbr, name,
                      acad_org_code, acad_org, credits, offer_nbr, is_open
               FROM catalog_courses {where_sql} {order_sql} LIMIT ? OFFSET ?"#
        );

        let mut stmt = conn.prepare(&data_sql)?;
        let items: Vec<CatalogCourse> = stmt
            .query_map(rusqlite::params_from_iter(query_binds.iter()), |r| {
                Ok(CatalogCourse {
                    id: r.get(0)?,
                    university: r.get(1)?,
                    career_code: r.get(2)?,
                    career: r.get(3)?,
                    course_id: r.get(4)?,
                    catalog_nbr: r.get(5)?,
                    name: r.get(6)?,
                    acad_org_code: r.get(7)?,
                    acad_org: r.get(8)?,
                    credits: r.get(9)?,
                    offer_nbr: r.get(10)?,
                    is_open: r.get::<_, i32>(11)? != 0,
                    already_enrolled: false,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|mut item| {
                let code_key = normalize_key(&item.course_id);
                let name_key = normalize_key(&item.name);
                item.already_enrolled = enrolled_codes.contains(&code_key)
                    || enrolled_names.contains(&name_key);
                item
            })
            .collect();

        let total_usize = total_matches as usize;
        let total_pages = total_usize.div_ceil(page_sz).max(1);

        Ok(CatalogSearchResponse {
            total_matches: total_usize,
            page: cur_page,
            page_size: page_sz,
            total_pages,
            items,
        })
    }

    pub fn get_catalog_course(&self, id: &str) -> AppResult<CatalogCourse> {
        self.ensure_puj_catalog_loaded()?;
        let conn = self.lock()?;
        conn.query_row(
            r#"SELECT id, university, career_code, career, course_id, catalog_nbr, name,
                      acad_org_code, acad_org, credits, offer_nbr, is_open
               FROM catalog_courses WHERE id = ?1 OR course_id = ?1 LIMIT 1"#,
            params![id],
            |r| {
                Ok(CatalogCourse {
                    id: r.get(0)?,
                    university: r.get(1)?,
                    career_code: r.get(2)?,
                    career: r.get(3)?,
                    course_id: r.get(4)?,
                    catalog_nbr: r.get(5)?,
                    name: r.get(6)?,
                    acad_org_code: r.get(7)?,
                    acad_org: r.get(8)?,
                    credits: r.get(9)?,
                    offer_nbr: r.get(10)?,
                    is_open: r.get::<_, i32>(11)? != 0,
                    already_enrolled: false,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("Asignatura del catálogo {id}")))
    }

    pub fn enroll_from_catalog(&self, req: EnrollCatalogRequest) -> AppResult<Course> {
        let item = self.get_catalog_course(&req.catalog_id)?;
        let existing = self.list_courses(None)?;
        let code_key = normalize_key(&item.course_id);
        let name_key = normalize_key(&item.name);

        if let Some(found) = existing.into_iter().find(|c| {
            (!code_key.is_empty() && normalize_key(&c.code) == code_key)
                || normalize_key(&c.name) == name_key
        }) {
            return Ok(found);
        }

        let summary = format!(
            "{} · {} ({}) · Catálogo {}",
            item.university, item.acad_org, item.career, item.catalog_nbr
        );

        self.create_course(CreateCourseRequest {
            semester_id: None,
            code: Some(item.course_id.clone()),
            name: item.name.clone(),
            professor: req.professor,
            room: req.room,
            credits: Some(if item.credits > 0.0 { item.credits } else { 2.0 }),
            color: Some(pick_course_color(&format!("{}-{}", item.acad_org_code, item.name))),
            max_absences: Some(req.max_absences.unwrap_or(8)),
            target_grade: Some(req.target_grade.unwrap_or(4.2)),
            notes_summary: Some(summary),
        })
    }
}
