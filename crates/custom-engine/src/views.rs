//! Saved view validation and pivot aggregation.

use serde_json::{Map, Value};

/// Validate a saved view config.
pub fn validate_view_config(kind: &str, config: &Value) -> Result<(), String> {
    match kind {
        "table" => Ok(()),
        "kanban" => {
            if config
                .get("kanban_field")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
            {
                Err("kanban views need a kanban field".into())
            } else {
                Ok(())
            }
        }
        "gantt" => {
            if config
                .get("start_field")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
                || config.get("end_field").and_then(Value::as_str).unwrap_or("").is_empty()
            {
                Err("gantt views need start and end fields".into())
            } else {
                Ok(())
            }
        }
        "calendar" => {
            if config
                .get("date_field")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
            {
                Err("calendar views need a date field".into())
            } else {
                Ok(())
            }
        }
        "pivot" => {
            if config.get("rows").and_then(Value::as_str).unwrap_or("").is_empty()
                || config.get("values").and_then(Value::as_str).unwrap_or("").is_empty()
            {
                Err("pivot views need row and value fields".into())
            } else {
                Ok(())
            }
        }
        other => Err(format!("unknown view kind {other}")),
    }
}

/// Pivot aggregation matching SQL SUM/COUNT grouping.
pub fn aggregate_pivot(rows: &[Value], row_field: &str, col_field: &str, value_field: &str, agg: &str) -> Vec<Value> {
    let mut groups: Vec<(String, String, Vec<f64>)> = Vec::new();
    for row in rows {
        let r = cell(row, row_field);
        let c = cell(row, col_field);
        let n = number(row, value_field);
        if let Some((_, _, bucket)) = groups.iter_mut().find(|(gr, gc, _)| gr == &r && gc == &c) {
            bucket.push(n);
        } else {
            groups.push((r, c, vec![n]));
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    groups
        .into_iter()
        .map(|(row, col, nums)| {
            let value = match agg {
                "count" => nums.len() as f64,
                "avg" => {
                    if nums.is_empty() {
                        0.0
                    } else {
                        nums.iter().sum::<f64>() / nums.len() as f64
                    }
                }
                "min" => nums.iter().copied().fold(f64::INFINITY, f64::min),
                "max" => nums.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                _ => nums.iter().sum(),
            };
            let mut map = Map::new();
            map.insert("row".into(), Value::String(row));
            map.insert("column".into(), Value::String(col));
            map.insert(
                "value".into(),
                serde_json::Number::from_f64(value)
                    .map(Value::Number)
                    .unwrap_or(Value::from(0)),
            );
            Value::Object(map)
        })
        .collect()
}

fn cell(row: &Value, field: &str) -> String {
    row.get(field)
        .map(|v| match v {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_default()
}

fn number(row: &Value, field: &str) -> f64 {
    row.get(field)
        .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|n| n as f64)))
        .or_else(|| row.get(field).and_then(Value::as_str).and_then(|s| s.parse().ok()))
        .unwrap_or(0.0)
}
