//! Working-day arithmetic, dependency cascade, cycles, critical path, and conflicts.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::DomainError;

/// One schedule task used by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineTask {
    /// Task id.
    pub id: String,
    /// Inclusive start date.
    pub start: NaiveDate,
    /// Inclusive end date.
    pub end: NaiveDate,
    /// Working-day duration.
    pub duration_days: i64,
    /// Milestone tasks have zero duration.
    pub is_milestone: bool,
}

/// Finish-to-start and related links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineDep {
    /// Predecessor task id.
    pub predecessor: String,
    /// Successor task id.
    pub successor: String,
    /// `FS`, `SS`, `FF`, or `SF`.
    pub dep_type: String,
    /// Lag in working days; negative is lead.
    pub lag_days: i64,
}

/// Resource assignment window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineAssignment {
    /// Assignment id.
    pub id: String,
    /// Task id.
    pub task_id: String,
    /// Resource id.
    pub resource_id: String,
    /// Resource kind (`crew`, `employee`, `subcontractor`, `equipment`).
    pub resource_kind: String,
    /// Inclusive start.
    pub start: NaiveDate,
    /// Inclusive end.
    pub end: NaiveDate,
}

/// Detected schedule conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineConflict {
    /// Stable kind.
    pub kind: String,
    /// `high` or `medium`.
    pub severity: String,
    /// Human summary.
    pub message: String,
    /// Task to jump to.
    pub task_id: String,
    /// Related resource, if any.
    pub resource_id: Option<String>,
}

/// True when `date` is a working day.
pub fn is_working_day(date: NaiveDate, holidays: &BTreeSet<NaiveDate>) -> bool {
    !matches!(date.weekday(), Weekday::Sat | Weekday::Sun) && !holidays.contains(&date)
}

/// Next working day on or after `date`.
pub fn next_working_day(mut date: NaiveDate, holidays: &BTreeSet<NaiveDate>) -> NaiveDate {
    while !is_working_day(date, holidays) {
        date += Duration::days(1);
    }
    date
}

/// Previous working day on or before `date`.
pub fn prev_working_day(mut date: NaiveDate, holidays: &BTreeSet<NaiveDate>) -> NaiveDate {
    while !is_working_day(date, holidays) {
        date -= Duration::days(1);
    }
    date
}

/// Add `days` working days to `start`. Zero stays on the next working day.
pub fn add_working_days(start: NaiveDate, days: i64, holidays: &BTreeSet<NaiveDate>) -> NaiveDate {
    if days == 0 {
        return next_working_day(start, holidays);
    }
    let step = if days > 0 { 1 } else { -1 };
    let mut remaining = days.abs();
    let mut cursor = start;
    while remaining > 0 {
        cursor += Duration::days(step);
        if is_working_day(cursor, holidays) {
            remaining -= 1;
        }
    }
    cursor
}

/// Inclusive working-day duration from start through end.
pub fn working_duration(start: NaiveDate, end: NaiveDate, holidays: &BTreeSet<NaiveDate>) -> i64 {
    if end < start {
        return 0;
    }
    let mut count = 0;
    let mut cursor = start;
    while cursor <= end {
        if is_working_day(cursor, holidays) {
            count += 1;
        }
        cursor += Duration::days(1);
    }
    count
}

/// End date for a start and working-day duration (minimum 1 unless milestone).
pub fn end_from_duration(
    start: NaiveDate,
    duration_days: i64,
    milestone: bool,
    holidays: &BTreeSet<NaiveDate>,
) -> NaiveDate {
    let start = next_working_day(start, holidays);
    if milestone || duration_days <= 1 {
        return start;
    }
    add_working_days(start, duration_days - 1, holidays)
}

/// Reject a cyclic dependency graph.
pub fn detect_cycle(task_ids: &[String], deps: &[EngineDep]) -> Result<(), DomainError> {
    let mut incoming: BTreeMap<&str, usize> = task_ids.iter().map(|id| (id.as_str(), 0)).collect();
    let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for dep in deps {
        if incoming.contains_key(dep.predecessor.as_str()) && incoming.contains_key(dep.successor.as_str()) {
            *incoming.entry(dep.successor.as_str()).or_insert(0) += 1;
            edges
                .entry(dep.predecessor.as_str())
                .or_default()
                .push(dep.successor.as_str());
        }
    }
    let mut queue: VecDeque<&str> = incoming.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
    let mut seen = 0usize;
    while let Some(id) = queue.pop_front() {
        seen += 1;
        if let Some(next) = edges.get(id) {
            for succ in next {
                if let Some(count) = incoming.get_mut(succ) {
                    *count -= 1;
                    if *count == 0 {
                        queue.push_back(succ);
                    }
                }
            }
        }
    }
    if seen != incoming.len() {
        Err(DomainError::Invalid("schedule dependency cycle".into()))
    } else {
        Ok(())
    }
}

fn earliest_successor_start(
    pred: &EngineTask,
    succ: &EngineTask,
    dep: &EngineDep,
    holidays: &BTreeSet<NaiveDate>,
) -> NaiveDate {
    match dep.dep_type.as_str() {
        "SS" => add_working_days(pred.start, dep.lag_days, holidays),
        "FF" => {
            let finish = add_working_days(pred.end, dep.lag_days, holidays);
            if succ.duration_days <= 1 {
                finish
            } else {
                add_working_days(finish, -(succ.duration_days - 1), holidays)
            }
        }
        "SF" => {
            let finish = add_working_days(pred.start, dep.lag_days, holidays);
            if succ.duration_days <= 1 {
                finish
            } else {
                add_working_days(finish, -(succ.duration_days - 1), holidays)
            }
        }
        _ => add_working_days(pred.end, dep.lag_days + 1, holidays),
    }
}

/// Cascade successors after a predecessor move. Returns updated tasks.
pub fn cascade(
    tasks: &[EngineTask],
    deps: &[EngineDep],
    holidays: &BTreeSet<NaiveDate>,
) -> Result<Vec<EngineTask>, DomainError> {
    let ids: Vec<String> = tasks.iter().map(|t| t.id.clone()).collect();
    detect_cycle(&ids, deps)?;
    let mut by_id: BTreeMap<String, EngineTask> = tasks.iter().cloned().map(|t| (t.id.clone(), t)).collect();
    let mut changed = true;
    let mut guard = 0;
    while changed && guard < 10_000 {
        changed = false;
        guard += 1;
        for dep in deps {
            let Some(pred) = by_id.get(&dep.predecessor).cloned() else {
                continue;
            };
            let Some(succ) = by_id.get(&dep.successor).cloned() else {
                continue;
            };
            let earliest = earliest_successor_start(&pred, &succ, dep, holidays);
            if succ.start < earliest {
                let start = next_working_day(earliest, holidays);
                let end = end_from_duration(start, succ.duration_days, succ.is_milestone, holidays);
                by_id.insert(succ.id.clone(), EngineTask { start, end, ..succ });
                changed = true;
            }
        }
    }
    Ok(tasks
        .iter()
        .map(|t| by_id.get(&t.id).cloned().unwrap_or_else(|| t.clone()))
        .collect())
}

/// Tasks on the longest duration path.
pub fn critical_path(tasks: &[EngineTask], deps: &[EngineDep]) -> Vec<String> {
    let duration: BTreeMap<&str, i64> = tasks.iter().map(|t| (t.id.as_str(), t.duration_days.max(1))).collect();
    let mut pred_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for dep in deps {
        pred_of
            .entry(dep.successor.as_str())
            .or_default()
            .push(dep.predecessor.as_str());
    }
    let mut best: BTreeMap<&str, i64> = BTreeMap::new();
    let mut via: BTreeMap<&str, &str> = BTreeMap::new();
    let ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    for _ in 0..ids.len() {
        for id in &ids {
            let mut score = *duration.get(id).unwrap_or(&1);
            let mut from = None;
            if let Some(preds) = pred_of.get(id) {
                for pred in preds {
                    let cand = best.get(pred).copied().unwrap_or(*duration.get(pred).unwrap_or(&1))
                        + *duration.get(id).unwrap_or(&1);
                    if cand > score {
                        score = cand;
                        from = Some(*pred);
                    }
                }
            }
            best.insert(*id, score);
            if let Some(pred) = from {
                via.insert(*id, pred);
            }
        }
    }
    let Some((end, _)) = best.iter().max_by_key(|(_, score)| *score) else {
        return Vec::new();
    };
    let mut path = vec![(*end).to_string()];
    let mut cursor = *end;
    while let Some(pred) = via.get(cursor) {
        path.push((*pred).to_string());
        cursor = pred;
    }
    path.reverse();
    let _ = duration;
    path
}

fn overlaps(a_start: NaiveDate, a_end: NaiveDate, b_start: NaiveDate, b_end: NaiveDate) -> bool {
    a_start <= b_end && b_start <= a_end
}

/// Overlap, equipment overlap, and predecessor violations.
pub fn detect_conflicts(
    tasks: &[EngineTask],
    deps: &[EngineDep],
    assignments: &[EngineAssignment],
    holidays: &BTreeSet<NaiveDate>,
) -> Vec<EngineConflict> {
    let mut out = Vec::new();
    for (i, left) in assignments.iter().enumerate() {
        for right in assignments.iter().skip(i + 1) {
            if left.resource_id == right.resource_id && overlaps(left.start, left.end, right.start, right.end) {
                let equipment = left.resource_kind == "equipment" || right.resource_kind == "equipment";
                out.push(EngineConflict {
                    kind: if equipment {
                        "equipment_overlap".into()
                    } else {
                        "resource_overlap".into()
                    },
                    severity: "high".into(),
                    message: if equipment {
                        "Equipment is double-booked".into()
                    } else {
                        "Resource is double-booked".into()
                    },
                    task_id: right.task_id.clone(),
                    resource_id: Some(right.resource_id.clone()),
                });
            }
        }
    }
    let by_id: BTreeMap<&str, &EngineTask> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for dep in deps {
        let (Some(pred), Some(succ)) = (by_id.get(dep.predecessor.as_str()), by_id.get(dep.successor.as_str())) else {
            continue;
        };
        let earliest = earliest_successor_start(pred, succ, dep, holidays);
        if succ.start < earliest {
            out.push(EngineConflict {
                kind: "predecessor".into(),
                severity: "high".into(),
                message: "Successor starts before the predecessor allows".into(),
                task_id: succ.id.clone(),
                resource_id: None,
            });
        }
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.task_id.cmp(&b.task_id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn p5_t1_working_days_skip_weekends_and_holidays() {
        let mut holidays = BTreeSet::new();
        holidays.insert(d(2026, 12, 25));
        // Friday 2026-12-18 plus 1 working day is Monday 2026-12-21.
        assert_eq!(add_working_days(d(2026, 12, 18), 1, &holidays), d(2026, 12, 21));
        // Thursday 2026-12-24 plus 1 working day skips Christmas and weekend → Monday 2026-12-28.
        assert_eq!(add_working_days(d(2026, 12, 24), 1, &holidays), d(2026, 12, 28));
        assert_eq!(working_duration(d(2026, 12, 21), d(2026, 12, 25), &holidays), 4);
    }

    #[test]
    fn p5_t1_cascade_fs_ss_ff_sf_and_cycle() {
        let holidays = BTreeSet::new();
        let tasks = vec![
            EngineTask {
                id: "a".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 22),
                duration_days: 2,
                is_milestone: false,
            },
            EngineTask {
                id: "b".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 21),
                duration_days: 1,
                is_milestone: false,
            },
        ];
        let fs = cascade(
            &tasks,
            &[EngineDep {
                predecessor: "a".into(),
                successor: "b".into(),
                dep_type: "FS".into(),
                lag_days: 0,
            }],
            &holidays,
        )
        .unwrap();
        assert_eq!(fs[1].start, d(2026, 12, 23));
        let ss = cascade(
            &tasks,
            &[EngineDep {
                predecessor: "a".into(),
                successor: "b".into(),
                dep_type: "SS".into(),
                lag_days: 1,
            }],
            &holidays,
        )
        .unwrap();
        assert_eq!(ss[1].start, d(2026, 12, 22));
        let ff = cascade(
            &tasks,
            &[EngineDep {
                predecessor: "a".into(),
                successor: "b".into(),
                dep_type: "FF".into(),
                lag_days: 0,
            }],
            &holidays,
        )
        .unwrap();
        assert_eq!(ff[1].end, d(2026, 12, 22));
        let sf = cascade(
            &tasks,
            &[EngineDep {
                predecessor: "a".into(),
                successor: "b".into(),
                dep_type: "SF".into(),
                lag_days: 0,
            }],
            &holidays,
        )
        .unwrap();
        assert_eq!(sf[1].end, d(2026, 12, 21));
        let cycle = detect_cycle(
            &["a".into(), "b".into()],
            &[
                EngineDep {
                    predecessor: "a".into(),
                    successor: "b".into(),
                    dep_type: "FS".into(),
                    lag_days: 0,
                },
                EngineDep {
                    predecessor: "b".into(),
                    successor: "a".into(),
                    dep_type: "FS".into(),
                    lag_days: 0,
                },
            ],
        );
        assert!(cycle.is_err());
    }

    #[test]
    fn p5_t2_conflict_cases() {
        let holidays = BTreeSet::new();
        let tasks = vec![
            EngineTask {
                id: "a".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 22),
                duration_days: 2,
                is_milestone: false,
            },
            EngineTask {
                id: "b".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 21),
                duration_days: 1,
                is_milestone: false,
            },
        ];
        let assignments = vec![
            EngineAssignment {
                id: "1".into(),
                task_id: "a".into(),
                resource_id: "crew".into(),
                resource_kind: "crew".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 22),
            },
            EngineAssignment {
                id: "2".into(),
                task_id: "b".into(),
                resource_id: "crew".into(),
                resource_kind: "crew".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 21),
            },
            EngineAssignment {
                id: "3".into(),
                task_id: "a".into(),
                resource_id: "lift".into(),
                resource_kind: "equipment".into(),
                start: d(2026, 12, 21),
                end: d(2026, 12, 22),
            },
            EngineAssignment {
                id: "4".into(),
                task_id: "b".into(),
                resource_id: "lift".into(),
                resource_kind: "equipment".into(),
                start: d(2026, 12, 22),
                end: d(2026, 12, 22),
            },
        ];
        let conflicts = detect_conflicts(
            &tasks,
            &[EngineDep {
                predecessor: "a".into(),
                successor: "b".into(),
                dep_type: "FS".into(),
                lag_days: 0,
            }],
            &assignments,
            &holidays,
        );
        let kinds: Vec<_> = conflicts.iter().map(|c| c.kind.as_str()).collect();
        assert!(kinds.contains(&"resource_overlap"));
        assert!(kinds.contains(&"equipment_overlap"));
        assert!(kinds.contains(&"predecessor"));
    }
}
