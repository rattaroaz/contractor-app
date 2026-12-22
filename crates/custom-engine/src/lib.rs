//! Metadata, custom records, workflows, automations, views, packs, and agent schemas.

mod automation;
mod fields;
mod packs;
mod schema;
mod views;
mod workflow;

pub use automation::{MAX_CASCADE_DEPTH, action_kinds, compile_condition, detect_cycle, should_dedupe, trigger_kinds};
pub use fields::{
    FIELD_TYPES, FieldDef, RESERVED_WORDS, api_name_ok, validate_api_name, validate_field_value, validate_record,
};
pub use packs::{PackManifest, bundled_pack_ids, load_bundled_pack, pack_hash, validate_manifest};
pub use schema::{describe_entity_schema, json_schema_accepts, list_builtin_entities};
pub use views::{aggregate_pivot, validate_view_config};
pub use workflow::{
    GuardContext, TransitionDecision, builtin_workflow, evaluate_guard, job_workflow_allows, transition_allowed,
};

use ca_formula::{Context, Value as FormulaValue, eval};
use serde_json::{Map, Value};

/// Engine failure.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// Validation failed.
    #[error("{0}")]
    Invalid(String),
}

/// Recompute formula fields on a record. Rejects circular dependencies.
pub fn recompute_formulas(fields: &[FieldDef], values: &mut Map<String, Value>) -> Result<(), EngineError> {
    let named: Vec<(String, String)> = fields
        .iter()
        .filter(|field| field.field_type == "formula")
        .filter_map(|field| {
            field
                .formula_expression
                .as_ref()
                .map(|expr| (field.api_name.clone(), expr.clone()))
        })
        .collect();
    if named.is_empty() {
        return Ok(());
    }
    let cycle = ca_formula::detect_cycle(&named).map_err(|err| EngineError::Invalid(err.message))?;
    if !cycle.is_empty() {
        return Err(EngineError::Invalid(format!("circular formula {}", cycle.join(" -> "))));
    }
    let order = ca_formula::evaluation_order(&named).map_err(|err| EngineError::Invalid(err.message))?;
    for name in order {
        let Some(field) = fields.iter().find(|field| field.api_name == name) else {
            continue;
        };
        let Some(expr) = field.formula_expression.as_deref() else {
            continue;
        };
        let mut ctx = Context::new();
        for (key, value) in values.iter() {
            ctx.set(key.clone(), json_to_formula(value));
        }
        match eval(expr, &ctx) {
            FormulaValue::Error(err) => {
                return Err(EngineError::Invalid(format!("{}: {}", field.api_name, err.message)));
            }
            other => {
                values.insert(name, formula_to_json(&other));
            }
        }
    }
    Ok(())
}

/// Aggregate related numeric values.
pub fn rollup_values(kind: &str, numbers: &[f64], count: usize) -> Result<Value, EngineError> {
    match kind {
        "count" => Ok(Value::from(count as i64)),
        "sum" => Ok(json_number(numbers.iter().sum())),
        "avg" => {
            if numbers.is_empty() {
                Ok(Value::from(0))
            } else {
                Ok(json_number(numbers.iter().sum::<f64>() / numbers.len() as f64))
            }
        }
        "min" => Ok(json_number(numbers.iter().copied().fold(f64::INFINITY, f64::min))),
        "max" => Ok(json_number(numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max))),
        other => Err(EngineError::Invalid(format!("unknown rollup {other}"))),
    }
}

fn json_number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 {
        Value::from(value as i64)
    } else {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .unwrap_or(Value::from(0))
    }
}

fn json_to_formula(value: &Value) -> FormulaValue {
    match value {
        Value::Bool(v) => FormulaValue::Bool(*v),
        Value::Number(n) => FormulaValue::Number(n.to_string().parse().unwrap_or_default()),
        Value::String(text) => FormulaValue::Text(text.clone()),
        Value::Null => FormulaValue::Text(String::new()),
        other => FormulaValue::Text(other.to_string()),
    }
}

fn formula_to_json(value: &FormulaValue) -> Value {
    match value {
        FormulaValue::Number(n) => json_number(n.to_string().parse().unwrap_or(0.0)),
        FormulaValue::Bool(v) => Value::Bool(*v),
        FormulaValue::Text(t) | FormulaValue::Date(t) => Value::String(t.clone()),
        FormulaValue::Money { minor, .. } => Value::from(*minor),
        FormulaValue::Quantity { amount, .. } => json_number(amount.to_string().parse().unwrap_or(0.0)),
        FormulaValue::Error(err) => Value::String(err.message.clone()),
    }
}
