use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};

use crate::models::{
    parse_hhmm_to_minutes, weekday_name_es, AcademicAlert, AcademicAnalytics, AcademicEvent,
    AcademicOverviewGrades, AcademicTask, Course, CourseGradeSummary, Flashcard, GradeItem,
    ScheduleBlock, StudyHeatmapDay, StudyPlanSuggestion, StudySession,
};

/// Compute detailed weighted grade breakdown and "minimum needed on remaining weight"
/// for a single course on any grading scale (e.g. 0.0–5.0 with 3.0 passing in Colombia).
pub fn compute_course_grade_summary(
    course: Course,
    items: Vec<GradeItem>,
    scale_max: f64,
    passing_grade: f64,
) -> CourseGradeSummary {
    let mut graded_weight = 0.0_f64;
    let mut current_weighted_points = 0.0_f64;

    for item in &items {
        if let Some(score) = item.score {
            let normalized = if item.max_score > 0.0 && (item.max_score - scale_max).abs() > 1e-6 {
                (score / item.max_score) * scale_max
            } else {
                score
            };
            graded_weight += item.weight_percent;
            current_weighted_points += normalized * (item.weight_percent / 100.0);
        }
    }

    let remaining_weight = (100.0 - graded_weight).max(0.0);

    let current_average_on_graded = if graded_weight > 0.0 {
        Some(round2(current_weighted_points / (graded_weight / 100.0)))
    } else {
        None
    };

    let needed_to_pass = if remaining_weight > 0.001 {
        let raw = (passing_grade - current_weighted_points) / (remaining_weight / 100.0);
        Some(round2(raw.max(0.0)))
    } else {
        None
    };

    let target = if course.target_grade > 0.0 {
        course.target_grade.min(scale_max)
    } else {
        (passing_grade + (scale_max - passing_grade) * 0.5).min(scale_max)
    };

    let needed_for_target = if remaining_weight > 0.001 {
        let raw = (target - current_weighted_points) / (remaining_weight / 100.0);
        Some(round2(raw.max(0.0)))
    } else {
        None
    };

    let pass_status = if graded_weight <= 0.001 {
        "sin_notas"
    } else if current_weighted_points >= passing_grade - 1e-6 {
        "aprobado_seguro"
    } else if remaining_weight <= 0.001 {
        "imposible"
    } else {
        let need = needed_to_pass.unwrap_or(scale_max + 1.0);
        if need > scale_max + 1e-6 {
            "imposible"
        } else if need >= scale_max * 0.80 {
            "exigente"
        } else {
            "alcanzable"
        }
    }
    .to_string();

    let absence_percent = if course.max_absences > 0 {
        round1((course.absences as f64 / course.max_absences as f64) * 100.0)
    } else {
        0.0
    };

    CourseGradeSummary {
        course,
        items,
        graded_weight_percent: round1(graded_weight),
        remaining_weight_percent: round1(remaining_weight),
        current_weighted_points: round2(current_weighted_points),
        current_average_on_graded,
        needed_to_pass,
        needed_for_target,
        pass_status,
        absence_percent,
    }
}

pub fn compute_academic_overview(
    courses: Vec<Course>,
    all_items: Vec<GradeItem>,
    scale_max: f64,
    passing_grade: f64,
) -> AcademicOverviewGrades {
    let mut total_credits = 0.0_f64;
    let mut weighted_sum = 0.0_f64;
    let mut graded_credits = 0.0_f64;
    let mut projected_sum = 0.0_f64;
    let mut projected_credits = 0.0_f64;

    let mut summaries = Vec::with_capacity(courses.len());

    for course in courses {
        let items: Vec<GradeItem> = all_items
            .iter()
            .filter(|i| i.course_id == course.id)
            .cloned()
            .collect();
        let credits = course.credits.max(0.0);
        total_credits += credits;

        let summary = compute_course_grade_summary(course, items, scale_max, passing_grade);
        if let Some(avg) = summary.current_average_on_graded {
            if credits > 0.0 {
                weighted_sum += avg * credits;
                graded_credits += credits;
                projected_sum += avg * credits;
                projected_credits += credits;
            }
        } else if credits > 0.0 && summary.course.target_grade > 0.0 {
            projected_sum += summary.course.target_grade * credits;
            projected_credits += credits;
        }
        summaries.push(summary);
    }

    let semester_gpa = if graded_credits > 0.0 {
        Some(round2(weighted_sum / graded_credits))
    } else {
        None
    };

    let projected_gpa = if projected_credits > 0.0 {
        Some(round2(projected_sum / projected_credits))
    } else {
        None
    };

    AcademicOverviewGrades {
        scale_max,
        passing_grade,
        total_credits: round1(total_credits),
        semester_gpa,
        projected_gpa,
        courses: summaries,
    }
}

/// SuperMemo-2 (SM-2) spaced repetition update.
/// `quality` in 0..=5 (0=blackout, 2=hard fail, 3=hard pass, 4=good, 5=easy).
pub fn apply_sm2_review(card: &Flashcard, quality: u8, today: NaiveDate) -> (i32, f64, i32, String) {
    let q = quality.min(5) as i32;
    let mut repetitions = card.repetitions;
    let mut ease_factor = card.ease_factor;
    let interval_days: i32;

    if q < 3 {
        repetitions = 0;
        interval_days = 1;
    } else {
        interval_days = match repetitions {
            0 => 1,
            1 => 6,
            _ => ((card.interval_days.max(1) as f64) * ease_factor).round() as i32,
        };
        repetitions += 1;
    }

    let q_diff = (5 - q) as f64;
    ease_factor = ease_factor + (0.1 - q_diff * (0.08 + q_diff * 0.02));
    if ease_factor < 1.3 {
        ease_factor = 1.3;
    }
    ease_factor = round2(ease_factor);

    let next_date = today + Duration::days(interval_days as i64);
    (
        repetitions,
        ease_factor,
        interval_days,
        next_date.format("%Y-%m-%d").to_string(),
    )
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn minutes_to_hhmm(mins: i32) -> String {
    let c = mins.clamp(0, 23 * 60 + 59);
    format!("{:02}:{:02}", c / 60, c % 60)
}

/// Computes an 84-day (12-week) study heatmap, current/longest streak,
/// holistic Academic Health Score (0–100), actionable alerts, and
/// conflict-free study block suggestions ahead of upcoming exams.
#[allow(clippy::too_many_arguments)]
pub fn compute_academic_analytics(
    today: NaiveDate,
    grades: &AcademicOverviewGrades,
    blocks: &[ScheduleBlock],
    events: &[AcademicEvent],
    tasks: &[AcademicTask],
    sessions: &[StudySession],
    flashcards: &[Flashcard],
    weekly_goal_minutes: i32,
) -> AcademicAnalytics {
    // 1. Aggregate study minutes by YYYY-MM-DD across last 84 days
    let start_84 = today - Duration::days(83);
    let mut by_day: BTreeMap<String, i32> = BTreeMap::new();
    let mut weekly_minutes = 0_i32;
    let week_start = today - Duration::days(6);

    for s in sessions {
        let day_key = s.completed_at.get(0..10).unwrap_or("");
        if let Ok(dt) = NaiveDate::parse_from_str(day_key, "%Y-%m-%d") {
            if dt >= start_84 && dt <= today {
                *by_day.entry(day_key.to_string()).or_insert(0) += s.duration_minutes.max(0);
            }
            if dt >= week_start && dt <= today {
                weekly_minutes += s.duration_minutes.max(0);
            }
        }
    }

    let mut heatmap = Vec::with_capacity(84);
    let mut total_84 = 0_i32;
    let mut longest_streak = 0_i32;
    let mut running_streak = 0_i32;

    for offset in 0..84_i64 {
        let dt = start_84 + Duration::days(offset);
        let key = dt.format("%Y-%m-%d").to_string();
        let mins = *by_day.get(&key).unwrap_or(&0);
        total_84 += mins;
        if mins > 0 {
            running_streak += 1;
            if running_streak > longest_streak {
                longest_streak = running_streak;
            }
        } else {
            running_streak = 0;
        }
        let level = match mins {
            0 => 0,
            1..=25 => 1,
            26..=60 => 2,
            61..=119 => 3,
            _ => 4,
        };
        heatmap.push(StudyHeatmapDay {
            date: key,
            minutes: mins,
            level,
        });
    }

    // Current streak (counts backward from today, allowing today to still be in progress if yesterday was studied)
    let mut current_streak = 0_i32;
    let mut check_day = today;
    if *by_day.get(&check_day.format("%Y-%m-%d").to_string()).unwrap_or(&0) == 0 {
        check_day -= Duration::days(1);
    }
    while check_day >= start_84 {
        let k = check_day.format("%Y-%m-%d").to_string();
        if *by_day.get(&k).unwrap_or(&0) > 0 {
            current_streak += 1;
            check_day -= Duration::days(1);
        } else {
            break;
        }
    }

    // 2. Academic Health Score (0..=100)
    // - GPA ratio (40 pts)
    let gpa_pts = match grades.semester_gpa {
        Some(gpa) if grades.scale_max > 0.0 => {
            ((gpa / grades.scale_max).clamp(0.0, 1.0) * 40.0).round() as i32
        }
        _ => 30, // neutral baseline before grades arrive
    };

    // - Attendance safety margin (20 pts)
    let max_abs_ratio = grades
        .courses
        .iter()
        .map(|c| c.absence_percent / 100.0)
        .fold(0.0_f64, f64::max);
    let abs_pts = ((1.0 - max_abs_ratio.clamp(0.0, 1.0)) * 20.0).round() as i32;

    // - Task execution / overdue penalty (20 pts)
    let today_str = today.format("%Y-%m-%d").to_string();
    let overdue_tasks = tasks
        .iter()
        .filter(|t| {
            t.status != "done"
                && t.due_date
                    .as_deref()
                    .map(|d| d < today_str.as_str())
                    .unwrap_or(false)
        })
        .count();
    let pending_tasks = tasks.iter().filter(|t| t.status != "done").count();
    let task_pts = (20 - (overdue_tasks as i32 * 6) - ((pending_tasks as i32 - 3).max(0) * 2)).clamp(4, 20);

    // - Weekly study consistency vs goal (20 pts)
    let goal = weekly_goal_minutes.max(60) as f64;
    let study_pts = (((weekly_minutes as f64 / goal).clamp(0.0, 1.0) * 16.0)
        + (current_streak.min(4) as f64))
        .round() as i32;

    let health_score = (gpa_pts + abs_pts + task_pts + study_pts).clamp(0, 100);
    let health_label = match health_score {
        85..=100 => "Sobresaliente",
        70..=84 => "Sólido y en control",
        50..=69 => "Requiere foco",
        _ => "Atención prioritaria",
    }
    .to_string();

    // 3. Actionable Academic Alerts
    let mut alerts = Vec::new();
    for cs in &grades.courses {
        if cs.absence_percent >= 70.0 {
            alerts.push(AcademicAlert {
                severity: if cs.absence_percent >= 85.0 { "danger" } else { "warn" }.into(),
                title: format!("Margen de fallas bajo en {}", cs.course.name),
                detail: format!(
                    "Llevas {}/{} fallas ({:.0}%). Evita faltar a las próximas sesiones.",
                    cs.course.absences, cs.course.max_absences, cs.absence_percent
                ),
                action_route: "materias".into(),
                action_label: "Revisar materia".into(),
            });
        }
        if cs.pass_status == "exigente" || cs.pass_status == "imposible" {
            let need_txt = cs
                .needed_to_pass
                .map(|n| format!("{n:.2}"))
                .unwrap_or_else(|| "—".into());
            alerts.push(AcademicAlert {
                severity: if cs.pass_status == "imposible" { "danger" } else { "warn" }.into(),
                title: format!("Prioridad académica: {}", cs.course.name),
                detail: format!(
                    "Necesitas {} en el {:.0}% restante para aprobar. Simula escenarios en el calculador What-If.",
                    need_txt, cs.remaining_weight_percent
                ),
                action_route: "materias".into(),
                action_label: "Abrir simulador".into(),
            });
        }
    }

    if overdue_tasks > 0 {
        alerts.push(AcademicAlert {
            severity: "danger".into(),
            title: format!("Tienes {} entrega(s) vencida(s)", overdue_tasks),
            detail: "Revisa el tablero de tareas para reprogramar o cerrar pendientes críticos.".into(),
            action_route: "tareas".into(),
            action_label: "Ir a tareas".into(),
        });
    }

    let due_cards = flashcards
        .iter()
        .filter(|c| c.next_review <= today_str)
        .count();
    if due_cards >= 4 {
        alerts.push(AcademicAlert {
            severity: "info".into(),
            title: format!("{due_cards} tarjetas SM-2 listas para repasar"),
            detail: "Un repaso de 5 minutos hoy consolida tu memoria antes de los parciales.".into(),
            action_route: "estudio".into(),
            action_label: "Repasar ahora".into(),
        });
    }
    alerts.truncate(4);

    // 4. Smart Conflict-Free Study Plan ahead of upcoming exams/quizzes/deliverables
    let study_plan = suggest_study_plan(today, blocks, events);

    AcademicAnalytics {
        health_score,
        health_label,
        current_streak_days: current_streak,
        longest_streak_days: longest_streak,
        total_study_minutes_84d: total_84,
        weekly_goal_minutes: weekly_goal_minutes.max(60),
        weekly_study_minutes: weekly_minutes,
        heatmap,
        alerts,
        study_plan,
    }
}

pub fn suggest_study_plan(
    today: NaiveDate,
    blocks: &[ScheduleBlock],
    events: &[AcademicEvent],
) -> Vec<StudyPlanSuggestion> {
    let horizon = today + Duration::days(10);
    let mut target_events: Vec<&AcademicEvent> = events
        .iter()
        .filter(|e| {
            !e.completed
                && matches!(
                    e.category.as_str(),
                    "parcial" | "quiz" | "sustentacion" | "entrega"
                )
        })
        .filter(|e| {
            NaiveDate::parse_from_str(&e.event_date, "%Y-%m-%d")
                .map(|d| d >= today && d <= horizon)
                .unwrap_or(false)
        })
        .collect();
    target_events.sort_by(|a, b| a.event_date.cmp(&b.event_date));

    let mut suggestions = Vec::new();
    let mut used_slots: Vec<(String, i32, i32)> = Vec::new();

    for ev in target_events.into_iter().take(3) {
        let Ok(ev_date) = NaiveDate::parse_from_str(&ev.event_date, "%Y-%m-%d") else {
            continue;
        };
        // Candidate prep days: 1 or 2 days before the exam (or today if tomorrow/today)
        let mut candidate_days = Vec::new();
        for back in [2_i64, 1_i64, 0_i64] {
            let d = ev_date - Duration::days(back);
            if d >= today && d <= ev_date {
                candidate_days.push(d);
            }
        }

        let mut scheduled_for_ev = 0;
        for cand_date in candidate_days {
            if scheduled_for_ev >= 2 || suggestions.len() >= 5 {
                break;
            }
            let cand_str = cand_date.format("%Y-%m-%d").to_string();
            let wd = cand_date.weekday().number_from_monday() as u8;
            let mut busy: Vec<(i32, i32)> = Vec::new();

            for b in blocks.iter().filter(|b| b.day_of_week == wd) {
                if let (Some(s), Some(e)) = (
                    parse_hhmm_to_minutes(&b.start_time),
                    parse_hhmm_to_minutes(&b.end_time),
                ) {
                    busy.push((s, e));
                }
            }
            for existing in events.iter().filter(|e| e.event_date == cand_str) {
                if let (Some(s), Some(e)) = (
                    parse_hhmm_to_minutes(&existing.start_time),
                    parse_hhmm_to_minutes(&existing.end_time),
                ) {
                    busy.push((s, e));
                }
            }
            for (ud, us, ue) in &used_slots {
                if ud == &cand_str {
                    busy.push((*us, *ue));
                }
            }

            // If exam is on cand_date, don't suggest study AFTER exam starts
            let day_end = if cand_date == ev_date {
                parse_hhmm_to_minutes(&ev.start_time).unwrap_or(18 * 60) - 30
            } else {
                20 * 60
            };
            let day_start = 8 * 60;
            if day_end - day_start < 60 {
                continue;
            }

            busy.sort_by_key(|&(s, e)| (s, e));
            let mut merged: Vec<(i32, i32)> = Vec::new();
            for (s, e) in busy {
                let cs = s.max(day_start);
                let ce = e.min(day_end);
                if cs >= ce {
                    continue;
                }
                if let Some(last) = merged.last_mut() {
                    if cs <= last.1 {
                        last.1 = last.1.max(ce);
                        continue;
                    }
                }
                merged.push((cs, ce));
            }

            // Find first clean 90-min (or 60-min) gap with 15 min buffer after classes
            let mut cursor = day_start;
            let mut chosen: Option<(i32, i32)> = None;
            let mut gaps = Vec::new();
            for (s, e) in merged {
                if s > cursor {
                    gaps.push((cursor, s));
                }
                cursor = cursor.max(e + 15);
            }
            if cursor < day_end {
                gaps.push((cursor, day_end));
            }

            for (gs, ge) in gaps {
                let avail = ge - gs;
                if avail >= 90 {
                    chosen = Some((gs, gs + 90));
                    break;
                } else if avail >= 60 && chosen.is_none() {
                    chosen = Some((gs, gs + 60));
                }
            }

            if let Some((ss, se)) = chosen {
                used_slots.push((cand_str.clone(), ss, se));
                let days_before = (ev_date - cand_date).num_days();
                let reason = match days_before {
                    0 => format!("Repaso final antes de {}", ev.title),
                    1 => format!("Simulacro y ejercicios un día antes de {}", ev.title),
                    _ => format!("Sesión de preparación ({days_before} días antes de {})", ev.title),
                };
                suggestions.push(StudyPlanSuggestion {
                    event_date: cand_str,
                    day_name: weekday_name_es(wd).into(),
                    start_time: minutes_to_hhmm(ss),
                    end_time: minutes_to_hhmm(se),
                    duration_minutes: se - ss,
                    course_id: ev.course_id.clone(),
                    course_name: if ev.course_name.is_empty() {
                        ev.title.clone()
                    } else {
                        ev.course_name.clone()
                    },
                    target_event_title: ev.title.clone(),
                    reason,
                    color: ev.color.clone(),
                });
                scheduled_for_ev += 1;
            }
        }
    }

    suggestions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_course() -> Course {
        Course {
            id: "c1".into(),
            semester_id: "s1".into(),
            code: "MAT-101".into(),
            name: "Cálculo Diferencial".into(),
            professor: "Prof. Ramírez".into(),
            room: "ED67-302".into(),
            credits: 4.0,
            color: "#1E4D6B".into(),
            absences: 2,
            max_absences: 10,
            target_grade: 4.2,
            notes_summary: String::new(),
            created_at: String::new(),
        }
    }

    #[test]
    fn calculates_needed_grade_to_pass_and_target() {
        let items = vec![
            GradeItem {
                id: "g1".into(),
                course_id: "c1".into(),
                name: "Parcial 1".into(),
                weight_percent: 30.0,
                score: Some(2.5),
                max_score: 5.0,
                due_date: None,
                notes: String::new(),
                created_at: String::new(),
            },
            GradeItem {
                id: "g2".into(),
                course_id: "c1".into(),
                name: "Talleres".into(),
                weight_percent: 20.0,
                score: Some(4.0),
                max_score: 5.0,
                due_date: None,
                notes: String::new(),
                created_at: String::new(),
            },
            GradeItem {
                id: "g3".into(),
                course_id: "c1".into(),
                name: "Final".into(),
                weight_percent: 50.0,
                score: None,
                max_score: 5.0,
                due_date: None,
                notes: String::new(),
                created_at: String::new(),
            },
        ];

        // Current weighted = 2.5*0.3 + 4.0*0.2 = 0.75 + 0.80 = 1.55
        // Remaining = 50%. To reach 3.0: (3.0 - 1.55) / 0.5 = 2.90
        let summary = compute_course_grade_summary(sample_course(), items, 5.0, 3.0);
        assert_eq!(summary.current_weighted_points, 1.55);
        assert_eq!(summary.graded_weight_percent, 50.0);
        assert_eq!(summary.remaining_weight_percent, 50.0);
        assert_eq!(summary.needed_to_pass, Some(2.9));
        assert_eq!(summary.pass_status, "alcanzable");
        assert_eq!(summary.absence_percent, 20.0);
    }

    #[test]
    fn detects_impossible_pass_scenario() {
        let items = vec![GradeItem {
            id: "g1".into(),
            course_id: "c1".into(),
            name: "Cortes 1 y 2".into(),
            weight_percent: 70.0,
            score: Some(1.0),
            max_score: 5.0,
            due_date: None,
            notes: String::new(),
            created_at: String::new(),
        }];
        // Current = 0.70; remaining = 30%; max possible additional = 1.50 -> 2.20 < 3.0
        let summary = compute_course_grade_summary(sample_course(), items, 5.0, 3.0);
        assert_eq!(summary.pass_status, "imposible");
    }

    #[test]
    fn sm2_progresses_intervals_and_resets_on_lapse() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let mut card = Flashcard {
            id: "f1".into(),
            course_id: None,
            course_name: "Cálculo".into(),
            front: "d/dx sin(x)".into(),
            back: "cos(x)".into(),
            repetitions: 0,
            ease_factor: 2.5,
            interval_days: 0,
            next_review: "2026-03-10".into(),
            created_at: String::new(),
        };

        let (reps, ef, interval, next) = apply_sm2_review(&card, 4, today);
        assert_eq!(reps, 1);
        assert_eq!(interval, 1);
        assert_eq!(next, "2026-03-11");
        card.repetitions = reps;
        card.ease_factor = ef;
        card.interval_days = interval;

        let (reps2, ef2, interval2, next2) = apply_sm2_review(&card, 5, today);
        assert_eq!(reps2, 2);
        assert_eq!(interval2, 6);
        assert!(ef2 > ef);
        assert_eq!(next2, "2026-03-16");

        card.repetitions = reps2;
        card.ease_factor = ef2;
        card.interval_days = interval2;
        let (reps3, _, interval3, _) = apply_sm2_review(&card, 1, today);
        assert_eq!(reps3, 0);
        assert_eq!(interval3, 1);
    }

    #[test]
    fn computes_analytics_heatmap_streak_and_study_plan() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let overview = AcademicOverviewGrades {
            scale_max: 5.0,
            passing_grade: 3.0,
            total_credits: 4.0,
            semester_gpa: Some(4.2),
            projected_gpa: Some(4.3),
            courses: vec![],
        };
        let sessions = vec![
            StudySession {
                id: "s1".into(),
                course_id: None,
                course_name: "Cálculo".into(),
                mode: "pomodoro".into(),
                duration_minutes: 50,
                notes: String::new(),
                completed_at: "2026-03-10T10:00:00Z".into(),
            },
            StudySession {
                id: "s2".into(),
                course_id: None,
                course_name: "Cálculo".into(),
                mode: "pomodoro".into(),
                duration_minutes: 40,
                notes: String::new(),
                completed_at: "2026-03-09T10:00:00Z".into(),
            },
        ];
        let events = vec![AcademicEvent {
            id: "e1".into(),
            semester_id: "sem1".into(),
            course_id: None,
            title: "Parcial de Cálculo".into(),
            course_name: "Cálculo".into(),
            category: "parcial".into(),
            event_date: "2026-03-12".into(),
            start_time: "09:00".into(),
            end_time: "11:00".into(),
            location: "Salón 302".into(),
            description: String::new(),
            priority: "alta".into(),
            recurrence_rule: None,
            reminder_minutes: vec![60],
            weight_percent: Some(25.0),
            source: "voice".into(),
            original_transcript: None,
            audio_url: None,
            completed: false,
            color: "#C84B31".into(),
            created_at: String::new(),
        }];

        let an = compute_academic_analytics(today, &overview, &[], &events, &[], &sessions, &[], 300);
        assert_eq!(an.heatmap.len(), 84);
        assert_eq!(an.current_streak_days, 2);
        assert_eq!(an.weekly_study_minutes, 90);
        assert!(an.health_score >= 60);
        assert!(!an.study_plan.is_empty());
        assert_eq!(an.study_plan[0].duration_minutes, 90);
    }
}
