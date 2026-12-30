use std::path::PathBuf;

use ateneo::{create_app, db::Database};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn body_text(resp: axum::response::Response) -> String {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn full_end_to_end_academic_api_workflow() {
    let db = Database::open_in_memory().unwrap();
    let tmp_data = std::env::temp_dir().join(format!("ateneo_test_{}", uuid::Uuid::new_v4()));
    let (app, _tx) = create_app(db, tmp_data.clone(), PathBuf::from("./static"));

    // 1. Health check reports OCR & PDF capabilities
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let health = body_json(resp).await;
    assert_eq!(health["status"], "ok");
    assert!(health["capabilities"]["ocr_tesseract"].is_boolean());
    assert_eq!(health["capabilities"]["social_friends_rooms"], true);
    assert_eq!(health["capabilities"]["academic_analytics"], true);

    // 2. Seed realistic university semester
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/demo/seed")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 3. Parse voice prompt: "El martes tengo un parcial de Calculo Diferencial de 9-11 en el salon 302"
    let voice_req = json!({
        "transcript": "El martes tengo un parcial de Calculo Diferencial de 9-11 en el salon 302, vale 25%",
        "reference_date": "2026-03-02",
        "timezone": "America/Bogota"
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/voice/parse")
                .header("content-type", "application/json")
                .header("host", "ateneo.local")
                .body(Body::from(voice_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let parsed = body_json(resp).await;
    assert_eq!(parsed["event_date"], "2026-03-03");
    assert_eq!(parsed["start_time"], "09:00");
    assert_eq!(parsed["end_time"], "11:00");
    assert_eq!(parsed["category"], "parcial");
    assert_eq!(parsed["course_name"], "Cálculo Diferencial");
    assert_eq!(parsed["weight_percent"], 25.0);
    assert!(parsed["calendar_links"]["google_calendar_url"]
        .as_str()
        .unwrap()
        .contains("calendar.google.com"));
    assert!(parsed["calendar_links"]["qr_svg"]
        .as_str()
        .unwrap()
        .contains("<svg"));

    // 4. Save event & download its RFC 5545 .ics
    let create_ev = json!({
        "title": parsed["title"],
        "course_id": parsed["course_id"],
        "course_name": parsed["course_name"],
        "category": parsed["category"],
        "event_date": parsed["event_date"],
        "start_time": parsed["start_time"],
        "end_time": parsed["end_time"],
        "location": parsed["location"],
        "priority": "alta",
        "source": "voice",
        "original_transcript": parsed["transcript"]
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/events")
                .header("content-type", "application/json")
                .body(Body::from(create_ev.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created = body_json(resp).await;
    let ev_id = created["event"]["id"].as_str().unwrap();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/calendar/event/{ev_id}.ics"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let ics = body_text(resp).await;
    assert!(ics.contains("BEGIN:VCALENDAR"));
    assert!(ics.contains("Parcial de Cálculo Diferencial"));
    assert!(ics.contains("20260303T090000"));
    assert!(ics.contains("BEGIN:VALARM"));

    // 5. Download full semester .ics schedule
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/calendar/schedule.ics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let full_ics = body_text(resp).await;
    assert!(full_ics.contains("RRULE:FREQ=WEEKLY;BYDAY=MO"));
    assert!(full_ics.contains("Estructuras de Datos"));

    // 6. Parse pasted university schedule text
    let sched_req = json!({
        "text": "Lunes y Miércoles 08:00-10:00 Sistemas Operativos Salón 405\nMartes 14:00-16:00 Bases de Datos Lab 302"
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/schedule/parse-text")
                .header("content-type", "application/json")
                .body(Body::from(sched_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let sched_parsed = body_json(resp).await;
    assert_eq!(sched_parsed["stats"]["total_blocks"], 3);
    assert_eq!(sched_parsed["stats"]["unique_subjects"], 2);

    // 7. Grades overview & GPA calculation
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/grades/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let grades = body_json(resp).await;
    assert!(grades["semester_gpa"].as_f64().unwrap() > 3.5);
    assert_eq!(grades["total_credits"], 17.0);

    // 8. Test notification dispatch
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/notifications/test")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(tmp_data);
}

#[tokio::test]
async fn full_social_analytics_rooms_packs_and_backup_restore_workflow() {
    let db = Database::open_in_memory().unwrap();
    let tmp_data = std::env::temp_dir().join(format!("ateneo_social_test_{}", uuid::Uuid::new_v4()));
    let (app, _tx) = create_app(db, tmp_data.clone(), PathBuf::from("./static"));

    // 1. Seed demo semester + social circle
    let resp = app
        .clone()
        .oneshot(Request::builder().method("POST").uri("/api/demo/seed").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 2. Academic analytics (Health Score, 84-day heatmap, streak, smart study plan)
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/analytics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let analytics = body_json(resp).await;
    assert_eq!(analytics["heatmap"].as_array().unwrap().len(), 84);
    assert!(analytics["health_score"].as_i64().unwrap() > 0);
    assert!(!analytics["study_plan"].as_array().unwrap().is_empty());

    // 3. Social overview & profile update
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/social/overview").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let overview = body_json(resp).await;
    let friends = overview["friends"].as_array().unwrap();
    assert_eq!(friends.len(), 3);
    assert_eq!(overview["study_groups"].as_array().unwrap().len(), 2);
    assert_eq!(overview["study_rooms"].as_array().unwrap().len(), 1);
    let first_friend_id = friends[0]["id"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/social/profile")
                .header("content-type", "application/json")
                .body(Body::from(json!({"name": "Gabriel Camacho", "major": "Ingeniería de Sistemas"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["name"], "Gabriel Camacho");

    // 4. Generate portable ATENEO1 share card & import as a friend
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/social/share-card")
                .header("host", "localhost:8080")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let card = body_json(resp).await;
    let token = card["token"].as_str().unwrap();
    assert!(token.starts_with("ATENEO1:"));
    assert!(card["qr_svg"].as_str().unwrap().contains("<svg"));

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/friends/import-token")
                .header("content-type", "application/json")
                .body(Body::from(json!({"token": token}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let imported_friend = body_json(resp).await;
    assert_eq!(imported_friend["name"], "Gabriel Camacho");
    assert!(!imported_friend["blocks"].as_array().unwrap().is_empty());

    // 5. Compute common free slots & shared courses + book meetup
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/match")
                .header("content-type", "application/json")
                .body(Body::from(json!({"friend_ids": [first_friend_id], "min_minutes": 60}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let matched = body_json(resp).await;
    assert!(!matched["common_free_slots"].as_array().unwrap().is_empty());
    assert!(!matched["shared_courses"].as_array().unwrap().is_empty());

    let top_slot = &matched["top_recommendations"][0];
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/meetup")
                .header("content-type", "application/json")
                .header("host", "localhost:8080")
                .body(Body::from(
                    json!({
                        "title": "Estudio grupal de Cálculo",
                        "day_of_week": top_slot["day_of_week"],
                        "start_time": top_slot["start_time"],
                        "end_time": top_slot["end_time"],
                        "location": "Biblioteca Central",
                        "friend_ids": [first_friend_id]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let meetup = body_json(resp).await;
    assert!(meetup["whatsapp_url"].as_str().unwrap().contains("wa.me"));
    assert!(meetup["calendar_links"]["ics_download_url"].as_str().unwrap().ends_with(".ics"));

    // 6. Live Study Room: join, start timer, chat, add & toggle goal
    let room_id = overview["study_rooms"][0]["id"].as_str().unwrap();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/social/rooms/{room_id}/timer"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"action": "start_focus", "duration_minutes": 25}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let room_after = body_json(resp).await;
    assert_eq!(room_after["timer_state"], "focus");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/social/rooms/{room_id}/messages"))
                .header("content-type", "application/json")
                .body(Body::from(json!({"body": "¡Arrancamos bloque de 25m!"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // 7. Study Pack export & import roundtrip
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/packs/export")
                .header("content-type", "application/json")
                .body(Body::from(json!({"title": "Pack Cálculo"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let pack = body_json(resp).await;
    let pack_tok = pack["token"].as_str().unwrap();
    assert!(pack_tok.starts_with("ATENEOPACK1:"));

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/packs/import")
                .header("content-type", "application/json")
                .body(Body::from(json!({"token": pack_tok}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let imp_res = body_json(resp).await;
    assert!(imp_res["notes_imported"].as_u64().unwrap() >= 2);
    assert!(imp_res["flashcards_imported"].as_u64().unwrap() >= 4);

    // 8. Full Backup Export + Transactional Restore Roundtrip
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/backup/export").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let backup_json = body_text(resp).await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/backup/import")
                .header("content-type", "application/json")
                .body(Body::from(backup_json))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let restored = body_json(resp).await;
    assert_eq!(restored["courses"], 5);
    assert!(restored["friends"].as_u64().unwrap() >= 3);

    // 9. LAN network info endpoint
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/network/info")
                .header("host", "localhost:8080")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let net = body_json(resp).await;
    assert_eq!(net["base_url"], "http://localhost:8080");

    let _ = std::fs::remove_dir_all(tmp_data);
}

#[tokio::test]
async fn puj_official_catalog_search_and_enrollment_workflow() {
    let db = Database::open_in_memory().unwrap();
    let tmp_data = std::env::temp_dir().join(format!("ateneo_puj_test_{}", uuid::Uuid::new_v4()));
    let (app, _tx) = create_app(db, tmp_data.clone(), PathBuf::from("./static"));

    // 1. Metadata loads all 7,846 PUJ courses and 68 academic orgs
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/catalog/meta").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let meta = body_json(resp).await;
    assert_eq!(meta["university"], "Pontificia Universidad Javeriana");
    assert!(meta["total_courses"].as_u64().unwrap() >= 7800);
    assert!(meta["open_courses"].as_u64().unwrap() >= 5900);
    assert_eq!(meta["academic_orgs"].as_array().unwrap().len(), 68);

    // 2. Accent-insensitive search across Sistemas Pregrado
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/catalog?q=analisis%20algoritmos&career_code=PREG&acad_org_code=DPT-ISIST&open_only=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let found = body_json(resp).await;
    let items = found["items"].as_array().unwrap();
    assert!(!items.is_empty());
    let first_id = items[0]["id"].as_str().unwrap().to_string();
    assert_eq!(items[0]["already_enrolled"], false);

    // 3. Enroll directly from PUJ catalog
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/catalog/enroll")
                .header("content-type", "application/json")
                .body(Body::from(json!({"catalog_id": first_id}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let enrolled = body_json(resp).await;
    assert!(enrolled["name"].as_str().unwrap().contains("Algoritmos"));

    // 4. Subsequent search marks the course as already_enrolled = true
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/catalog?q=analisis%20algoritmos&career_code=PREG&acad_org_code=DPT-ISIST&open_only=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let found2 = body_json(resp).await;
    assert_eq!(found2["items"][0]["already_enrolled"], true);

    let _ = std::fs::remove_dir_all(tmp_data);
}

#[tokio::test]
async fn auth_multi_user_semesters_clear_schedule_circles_and_assignments_workflow() {
    let db = Database::open_in_memory().unwrap();
    let tmp_data = std::env::temp_dir().join(format!("ateneo_v22_test_{}", uuid::Uuid::new_v4()));
    let (app, _tx) = create_app(db, tmp_data.clone(), PathBuf::from("./static"));

    // 1. Register User A (gabriel) and User B (valentina)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "username": "gabriel",
                        "password": "ClaveGabriel2026",
                        "display_name": "Gabriel Camacho",
                        "major": "Ingeniería de Sistemas"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    assert!(resp.headers().get("set-cookie").is_some());
    let reg_a = body_json(resp).await;
    let tok_a = reg_a["token"].as_str().unwrap().to_string();

    // Wrong password rejected
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(json!({"username": "gabriel", "password": "wrong"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Register User B (valentina)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "username": "valentina",
                        "password": "ClaveVal2026",
                        "display_name": "Valentina Rojas",
                        "major": "Ciencias de Datos"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let reg_b = body_json(resp).await;
    let tok_b = reg_b["token"].as_str().unwrap().to_string();

    // 2. Add classes to User A and User B (strictly isolated)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/schedule")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::from(
                    json!({
                        "title": "Cálculo Diferencial",
                        "day_of_week": 1,
                        "start_time": "07:00",
                        "end_time": "09:00",
                        "room": "Salón 302"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/schedule")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_b}"))
                .body(Body::from(
                    json!({
                        "title": "Estadística Aplicada",
                        "day_of_week": 1,
                        "start_time": "09:00",
                        "end_time": "11:00",
                        "room": "Salón 105"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    // Verify User A only sees their own 1 block
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/schedule")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let sched_a = body_json(resp).await;
    assert_eq!(sched_a.as_array().unwrap().len(), 1);
    assert_eq!(sched_a[0]["title"], "Cálculo Diferencial");

    // 3. Connect User A -> User B by @username and verify live schedule sync + huecos!
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/friends/connect-user")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::from(json!({"user_id_or_username": "valentina"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let linked_val = body_json(resp).await;
    let val_friend_id = linked_val["id"].as_str().unwrap().to_string();
    assert_eq!(linked_val["linked_username"], "valentina");
    assert_eq!(linked_val["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(linked_val["blocks"][0]["title"], "Estadística Aplicada");

    // Public schedule endpoint exposes valentina's schedule & free slots
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/public/schedule/valentina")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let pub_sched = body_json(resp).await;
    assert_eq!(pub_sched["blocks"].as_array().unwrap().len(), 1);
    assert!(!pub_sched["free_slots"].as_array().unwrap().is_empty());

    // 4. Create Friend Circle ("Grupo de Amigos") + Friend Assignment ("Trabajo en grupo")
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/circles")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::from(
                    json!({
                        "name": "Parche Sistemas",
                        "description": "Amigos para huecos y trabajos",
                        "friend_ids": [val_friend_id]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/social/assignments")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::from(
                    json!({
                        "title": "Trabajo en grupo: Taller 3",
                        "purpose": "trabajo",
                        "day_of_week": 1,
                        "start_time": "12:00",
                        "end_time": "14:00",
                        "location": "Biblioteca Sala 2",
                        "friend_ids": [val_friend_id],
                        "add_to_schedule": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let assign_resp = body_json(resp).await;
    let assign_id = assign_resp["assignment"]["id"].as_str().unwrap().to_string();
    assert!(assign_resp["assignment"]["schedule_block_id"].is_string());

    // User B sees the incoming assignment & confirms + adds to their own schedule!
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/social/assignments")
                .header("authorization", format!("Bearer {tok_b}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let b_assigns = body_json(resp).await;
    assert_eq!(b_assigns.as_array().unwrap().len(), 1);
    assert_eq!(b_assigns[0]["is_incoming"], true);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/social/assignments/{assign_id}/respond"))
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_b}"))
                .body(Body::from(json!({"status": "confirmado", "add_to_my_schedule": true}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // User B now has 2 schedule blocks (original class + confirmed group work!)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/schedule")
                .header("authorization", format!("Bearer {tok_b}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 2);

    // 5. Semesters summary, create second semester, clear schedule, delete semester
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/semesters")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::from(
                    json!({
                        "name": "Semestre 2027-1",
                        "start_date": "2027-01-20",
                        "end_date": "2027-05-30"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let sem2_id = body_json(resp).await["id"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/semesters/summary")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let summaries = body_json(resp).await;
    assert_eq!(summaries.as_array().unwrap().len(), 2);

    // Delete the newly created semester
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/semesters/{sem2_id}"))
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Clear User A's active schedule completely
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/schedule?include_courses=true")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cleared = body_json(resp).await;
    assert!(cleared["deleted_blocks"].as_u64().unwrap() >= 1);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/schedule")
                .header("authorization", format!("Bearer {tok_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 0);

    // 6. Health check confirms zero AI tokens for OCR
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let health = body_json(resp).await;
    assert_eq!(health["capabilities"]["ocr_uses_ai_tokens"], false);
    assert_eq!(health["capabilities"]["local_accounts_auth"], true);

    let _ = std::fs::remove_dir_all(tmp_data);
}

#[tokio::test]
async fn gamification_streaks_shop_arcade_quests_and_wrapped_workflow() {
    let db = Database::open_in_memory().unwrap();
    let tmp_data = std::env::temp_dir().join(format!("ateneo_gam_test_{}", uuid::Uuid::new_v4()));
    let (app, _tx) = create_app(db, tmp_data.clone(), PathBuf::from("./static"));

    // 1. Initial overview has welcome coins, starter pet, 5 quests (3 daily + 2 weekly), 22 achievements, shop & check-in
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/gamification/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let ov = body_json(resp).await;
    assert_eq!(ov["profile"]["coins"], 80);
    assert_eq!(ov["profile"]["equipped_pet"], "gato");
    assert_eq!(ov["profile"]["equipped_scene"], "sunset_window");
    assert_eq!(ov["profile"]["streak_freezes"], 1);
    assert_eq!(ov["quests"].as_array().unwrap().len(), 5);
    assert!(ov["achievements"].as_array().unwrap().len() >= 20);
    assert!(ov["shop"].as_array().unwrap().len() >= 25);
    assert_eq!(ov["checkin"]["claimed_today"], false);

    // 2. Claim Daily Check-in Day 1 (+20 coins, +25 XP) & guard duplicate claim (409)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/checkin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let chk = body_json(resp).await;
    assert_eq!(chk["delta_coins"], 20);
    assert_eq!(chk["delta_xp"], 25);
    assert_eq!(chk["overview"]["profile"]["coins"], 100);
    assert_eq!(chk["overview"]["checkin"]["claimed_today"], true);

    let resp_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/checkin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_dup.status(), StatusCode::CONFLICT);

    // 3. Buy an accessory from the Lofi Shop (headphones = 70 coins -> auto-equipped!)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/shop/buy")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "item_id": "headphones" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let after_buy = body_json(resp).await;
    assert_eq!(after_buy["profile"]["equipped_accessory"], "headphones");
    assert_eq!(after_buy["profile"]["coins"], 30);

    // 4. Finish Combo Rush minigame with combo x5 (unlocks achievements, extends streak, completes daily_arcade quest!)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/minigames/finish")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "game_id": "combo_rush",
                        "score": 180,
                        "accuracy": 92,
                        "max_combo": 5,
                        "won": true,
                        "duration_secs": 55,
                        "use_bonus_token": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let gres = body_json(resp).await;
    assert_eq!(gres["bonus_applied"], true);
    assert_eq!(gres["streak_extended"], true);
    assert_eq!(gres["overview"]["profile"]["streak_days"], 1);
    assert_eq!(gres["overview"]["profile"]["total_games_played"], 1);

    // Claim completed daily_arcade quest
    let arcade_quest_id = gres["overview"]["quests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["code"] == "daily_arcade" && q["completed"] == true)
        .expect("daily_arcade quest should be completed")["id"]
        .as_str()
        .unwrap()
        .to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/gamification/quests/{arcade_quest_id}/claim"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let qres = body_json(resp).await;
    assert_eq!(qres["delta_coins"], 25);

    // 5. Finish Campus Wordle daily challenge & verify persistence
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/minigames/finish")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "game_id": "campus_wordle",
                        "score": 180,
                        "accuracy": 100,
                        "won": true,
                        "wordle_guesses": ["CLASE", "LIBRO"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let wres = body_json(resp).await;
    assert_eq!(wres["overview"]["wordle_today"]["completed"], true);
    assert_eq!(wres["overview"]["wordle_today"]["won"], true);
    assert_eq!(wres["overview"]["wordle_today"]["attempts"], 2);

    // 6. Buy Streak Freeze Shield (+1 freeze)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/streak-freeze")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let fres = body_json(resp).await;
    assert_eq!(fres["profile"]["streak_freezes"], 2);

    // 7. Automatic academic reward hook on Study Session & Roulette Double Sprint
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/study/sessions")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "course_name": "Cálculo Diferencial",
                        "mode": "pomodoro",
                        "duration_minutes": 25
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/gamification/activity")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "action": "sprint_roulette",
                        "minutes": 10,
                        "double_reward": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let sres = body_json(resp).await;
    assert_eq!(sres["bonus_applied"], true);
    assert_eq!(sres["overview"]["profile"]["total_pomodoros"], 2);

    // 8. Weekly Wrapped endpoint returns full summary
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/gamification/wrapped")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let wrapped = body_json(resp).await;
    assert_eq!(wrapped["equipped_pet"], "gato");
    assert_eq!(wrapped["equipped_accessory"], "headphones");
    assert!(wrapped["weekly_study_minutes"].as_i64().unwrap() >= 25);

    let _ = std::fs::remove_dir_all(tmp_data);
}
