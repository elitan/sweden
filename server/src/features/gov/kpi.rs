//! Deterministic KPI engine for Swedish ministries and active cabinet ministers.
//!
//! Pure functions with zero I/O so every metric and edge case (0 documents, unanswered
//! questions, insufficient cycle-time samples, cabinet reshuffles) is unit-tested exhaustively.

use chrono::{Datelike, Duration, NaiveDate};

use crate::db::{DocumentDocType, LegislativeChainCurrentStage};
use crate::features::gov::types::{
    AnswerSlaMetrics, CycleTimeMetrics, DepartmentKpiBundle, FrictionCounts, FrictionLevel,
    PipelineCounts, WeeklyActivityPoint,
};

/// Minimum number of completed multi-day legislative chains required before reporting median Cycle Time.
/// Below this threshold `median_days` is `None` so the UI displays an honest empty state.
pub const MIN_CYCLE_TIME_SAMPLES: i64 = 2;

/// Number of weekly buckets rendered in the activity sparkline.
pub const SPARKLINE_WEEKS: usize = 12;

/// Input projection of a legislative chain for KPI aggregation.
#[derive(Debug, Clone)]
pub struct ChainKpiRow {
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<FrictionLevel>,
}

/// Input projection of a document for KPI aggregation (SLA & 12-week activity).
#[derive(Debug, Clone)]
pub struct DocKpiRow {
    pub doc_type: DocumentDocType,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
}

/// Compute all department KPIs in one deterministic pass.
pub fn compute_department_kpis(
    chains: &[ChainKpiRow],
    docs: &[DocKpiRow],
    as_of: NaiveDate,
) -> DepartmentKpiBundle {
    DepartmentKpiBundle {
        pipeline: compute_pipeline_counts(chains),
        cycle_time: compute_cycle_time(chains, MIN_CYCLE_TIME_SAMPLES),
        answer_sla: compute_answer_sla(docs),
        friction: compute_friction_counts(chains),
        sparkline: compute_12_week_sparkline(docs, as_of),
        document_count: docs.len() as i64,
    }
}

pub fn compute_pipeline_counts(chains: &[ChainKpiRow]) -> PipelineCounts {
    let mut counts = PipelineCounts::default();
    for c in chains {
        match c.current_stage {
            LegislativeChainCurrentStage::Dir => counts.dir += 1,
            LegislativeChainCurrentStage::Sou => counts.sou += 1,
            LegislativeChainCurrentStage::Remiss => counts.remiss += 1,
            LegislativeChainCurrentStage::Lagradsremiss => counts.lagradsremiss += 1,
            LegislativeChainCurrentStage::Prop => counts.prop += 1,
            LegislativeChainCurrentStage::Bet => counts.bet += 1,
            LegislativeChainCurrentStage::Sfs => counts.sfs += 1,
        }
        counts.total += 1;
    }
    counts
}

/// Compute median Cycle Time (calendar days from `started_date` to `decided_date`) over completed
/// multi-day legislative chains. Returns `median_days: None` when sample size `< min_sample_size`.
pub fn compute_cycle_time(chains: &[ChainKpiRow], min_sample_size: i64) -> CycleTimeMetrics {
    let mut durations: Vec<i64> = chains
        .iter()
        .filter_map(|c| {
            let dec = c.decided_date?;
            let days = (dec - c.started_date).num_days();
            // Exclude zero-day / standalone same-day documents without an earlier pipeline stage
            if days > 0 { Some(days) } else { None }
        })
        .collect();

    durations.sort_unstable();
    let sample_size = durations.len() as i64;
    let median_days = if sample_size >= min_sample_size && !durations.is_empty() {
        let mid = durations.len() / 2;
        let median = if durations.len() % 2 == 1 {
            durations[mid] as f64
        } else {
            (durations[mid - 1] as f64 + durations[mid] as f64) / 2.0
        };
        Some(round1(median))
    } else {
        None
    };

    CycleTimeMetrics {
        median_days,
        sample_size,
        min_sample_size,
    }
}

/// Compute Answer SLA over parliamentary written questions (`fr`) and interpellations (`ip`).
///
/// Unanswered items are counted accurately in `unanswered_count` without biasing the average
/// response time. Returns `None` for averages when 0 questions have been answered.
pub fn compute_answer_sla(docs: &[DocKpiRow]) -> AnswerSlaMetrics {
    let mut total_questions: i64 = 0;
    let mut answered_count: i64 = 0;
    let mut unanswered_count: i64 = 0;
    let mut total_days: i64 = 0;
    let mut within_14: i64 = 0;

    for d in docs {
        if !matches!(d.doc_type, DocumentDocType::Fr | DocumentDocType::Ip) {
            continue;
        }
        total_questions += 1;
        if let Some(ans) = d.answered_date {
            let start = d.submitted_date.unwrap_or(d.published_date);
            let days = (ans - start).num_days().max(0);
            answered_count += 1;
            total_days += days;
            if days <= 14 {
                within_14 += 1;
            }
        } else {
            unanswered_count += 1;
        }
    }

    let (avg_response_days, within_14_days_pct) = if answered_count > 0 {
        let avg = round1(total_days as f64 / answered_count as f64);
        let pct = round1((within_14 as f64 / answered_count as f64) * 100.0);
        (Some(avg), Some(pct))
    } else {
        (None, None)
    };

    AnswerSlaMetrics {
        total_questions,
        answered_count,
        unanswered_count,
        avg_response_days,
        within_14_days_pct,
    }
}

pub fn compute_friction_counts(chains: &[ChainKpiRow]) -> FrictionCounts {
    let mut counts = FrictionCounts::default();
    for c in chains {
        if let Some(f) = c.friction_rating {
            match f {
                FrictionLevel::Approved => counts.approved += 1,
                FrictionLevel::Remarks => counts.remarks += 1,
                FrictionLevel::Rejected => counts.rejected += 1,
                FrictionLevel::Neutral => counts.neutral += 1,
            }
            counts.total_rated += 1;
        }
    }
    counts
}

/// Compute a 12-week chronological activity sparkline ending on the week containing `as_of`.
pub fn compute_12_week_sparkline(docs: &[DocKpiRow], as_of: NaiveDate) -> Vec<WeeklyActivityPoint> {
    // Align to Monday of the week containing `as_of`
    let days_from_monday = as_of.weekday().num_days_from_monday() as i64;
    let current_week_monday = as_of - Duration::days(days_from_monday);
    let first_week_monday = current_week_monday - Duration::days(7 * (SPARKLINE_WEEKS as i64 - 1));

    let mut buckets = vec![0_i64; SPARKLINE_WEEKS];
    for d in docs {
        let offset_days = (d.published_date - first_week_monday).num_days();
        if offset_days >= 0 {
            let week_idx = (offset_days / 7) as usize;
            if week_idx < SPARKLINE_WEEKS {
                buckets[week_idx] += 1;
            }
        }
    }

    buckets
        .into_iter()
        .enumerate()
        .map(|(i, count)| {
            let week_start = first_week_monday + Duration::days(7 * i as i64);
            let iso_week = week_start.iso_week().week();
            WeeklyActivityPoint {
                week_start,
                label: format!("v.{iso_week}"),
                count,
            }
        })
        .collect()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn zero_documents_returns_honest_empty_kpis() {
        let kpis = compute_department_kpis(&[], &[], d(2026, 12, 5));
        assert_eq!(kpis.pipeline.total, 0);
        assert_eq!(kpis.cycle_time.median_days, None);
        assert_eq!(kpis.cycle_time.sample_size, 0);
        assert_eq!(kpis.answer_sla.total_questions, 0);
        assert_eq!(kpis.answer_sla.avg_response_days, None);
        assert_eq!(kpis.answer_sla.within_14_days_pct, None);
        assert_eq!(kpis.friction.total_rated, 0);
        assert_eq!(kpis.sparkline.len(), 12);
        assert!(kpis.sparkline.iter().all(|p| p.count == 0));
    }

    #[test]
    fn cycle_time_respects_min_sample_size_and_computes_exact_median() {
        let one_chain = vec![ChainKpiRow {
            current_stage: LegislativeChainCurrentStage::Bet,
            started_date: d(2026, 1, 1),
            decided_date: Some(d(2026, 2, 10)),
            friction_rating: Some(FrictionLevel::Approved),
        }];
        let ct_one = compute_cycle_time(&one_chain, MIN_CYCLE_TIME_SAMPLES);
        assert_eq!(ct_one.sample_size, 1);
        assert_eq!(ct_one.median_days, None);

        // Even number of samples: 20, 40, 60, 100 -> median 50.0; same-day (0d) ignored
        let chains = vec![
            ChainKpiRow {
                current_stage: LegislativeChainCurrentStage::Bet,
                started_date: d(2026, 1, 1),
                decided_date: Some(d(2026, 1, 21)), // 20d
                friction_rating: None,
            },
            ChainKpiRow {
                current_stage: LegislativeChainCurrentStage::Bet,
                started_date: d(2026, 1, 1),
                decided_date: Some(d(2026, 2, 10)), // 40d
                friction_rating: None,
            },
            ChainKpiRow {
                current_stage: LegislativeChainCurrentStage::Bet,
                started_date: d(2026, 1, 1),
                decided_date: Some(d(2026, 3, 2)), // 60d
                friction_rating: None,
            },
            ChainKpiRow {
                current_stage: LegislativeChainCurrentStage::Sfs,
                started_date: d(2026, 1, 1),
                decided_date: Some(d(2026, 4, 11)), // 100d
                friction_rating: None,
            },
            ChainKpiRow {
                current_stage: LegislativeChainCurrentStage::Sfs,
                started_date: d(2026, 5, 1),
                decided_date: Some(d(2026, 5, 1)), // 0d standalone, ignored
                friction_rating: None,
            },
        ];
        let ct = compute_cycle_time(&chains, MIN_CYCLE_TIME_SAMPLES);
        assert_eq!(ct.sample_size, 4);
        assert_eq!(ct.median_days, Some(50.0));
    }

    #[test]
    fn answer_sla_handles_unanswered_and_exact_14_day_boundary() {
        let docs = vec![
            // Answered in 7 days (within 14)
            DocKpiRow {
                doc_type: DocumentDocType::Fr,
                published_date: d(2026, 9, 1),
                submitted_date: Some(d(2026, 9, 1)),
                answered_date: Some(d(2026, 9, 8)),
            },
            // Answered in exactly 14 days (within 14)
            DocKpiRow {
                doc_type: DocumentDocType::Ip,
                published_date: d(2026, 9, 1),
                submitted_date: Some(d(2026, 9, 1)),
                answered_date: Some(d(2026, 9, 15)),
            },
            // Answered in 24 days (outside 14)
            DocKpiRow {
                doc_type: DocumentDocType::Ip,
                published_date: d(2026, 9, 1),
                submitted_date: Some(d(2026, 9, 1)),
                answered_date: Some(d(2026, 9, 25)),
            },
            // Unanswered question (must not skew avg)
            DocKpiRow {
                doc_type: DocumentDocType::Fr,
                published_date: d(2026, 11, 27),
                submitted_date: Some(d(2026, 11, 26)),
                answered_date: None,
            },
            // Non-question doc (must be excluded from SLA)
            DocKpiRow {
                doc_type: DocumentDocType::Prop,
                published_date: d(2026, 11, 1),
                submitted_date: Some(d(2026, 11, 1)),
                answered_date: None,
            },
        ];

        let sla = compute_answer_sla(&docs);
        assert_eq!(sla.total_questions, 4);
        assert_eq!(sla.answered_count, 3);
        assert_eq!(sla.unanswered_count, 1);
        assert_eq!(sla.avg_response_days, Some(15.0)); // (7 + 14 + 24) / 3 = 15.0
        assert_eq!(sla.within_14_days_pct, Some(66.7)); // 2 / 3 = 66.7%
    }

    #[test]
    fn answer_sla_all_unanswered_returns_none_averages() {
        let docs = vec![DocKpiRow {
            doc_type: DocumentDocType::Fr,
            published_date: d(2026, 11, 27),
            submitted_date: Some(d(2026, 11, 27)),
            answered_date: None,
        }];
        let sla = compute_answer_sla(&docs);
        assert_eq!(sla.total_questions, 1);
        assert_eq!(sla.answered_count, 0);
        assert_eq!(sla.unanswered_count, 1);
        assert_eq!(sla.avg_response_days, None);
        assert_eq!(sla.within_14_days_pct, None);
    }

    #[test]
    fn sparkline_produces_exact_12_weeks_and_preserves_reshuffle_continuity() {
        // Documents from before and after a cabinet reshuffle on 2026-12-04 both count in the
        // department's 12-week activity sparkline (Invariant 2).
        let docs = vec![
            DocKpiRow {
                doc_type: DocumentDocType::Prop,
                published_date: d(2026, 10, 15), // pre-reshuffle
                submitted_date: None,
                answered_date: None,
            },
            DocKpiRow {
                doc_type: DocumentDocType::Prop,
                published_date: d(2026, 12, 3), // pre-reshuffle same week
                submitted_date: None,
                answered_date: None,
            },
            DocKpiRow {
                doc_type: DocumentDocType::Sou,
                published_date: d(2026, 12, 5), // post-reshuffle same week
                submitted_date: None,
                answered_date: None,
            },
            DocKpiRow {
                doc_type: DocumentDocType::Dir,
                published_date: d(2025, 1, 1), // outside 12-week window
                submitted_date: None,
                answered_date: None,
            },
        ];

        let points = compute_12_week_sparkline(&docs, d(2026, 12, 5));
        assert_eq!(points.len(), 12);
        let total: i64 = points.iter().map(|p| p.count).sum();
        assert_eq!(total, 3);
        // Latest week bucket (containing 2026-12-03 and 2026-12-05) has 2 docs
        assert_eq!(points.last().unwrap().count, 2);
    }
}
