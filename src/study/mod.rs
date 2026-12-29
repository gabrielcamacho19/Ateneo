use chrono::{Duration, NaiveDate};

use crate::models::{
    AcademicOverviewGrades, Course, CourseGradeSummary, Flashcard, GradeItem,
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
}
