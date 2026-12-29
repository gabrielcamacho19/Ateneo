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
    assert_eq!(health["capabilities"]["ocr_tesseract"], true);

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
