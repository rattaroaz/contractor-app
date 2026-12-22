//! Configurable workflows and built-in defaults matching pre-Phase-7 status tables.

use ca_formula::{Context, Value as FormulaValue, eval};
use serde_json::Value;

/// Guard evaluation inputs.
#[derive(Clone, Debug, Default)]
pub struct GuardContext {
    /// Record fields.
    pub fields: Vec<(String, Value)>,
}

/// Outcome of a transition attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransitionDecision {
    /// Allowed immediately.
    Allow,
    /// Guard failed.
    Blocked(String),
    /// Waiting on approval.
    NeedsApproval,
}

/// Built-in workflow states and transitions.
pub fn builtin_workflow(entity: &str) -> (Vec<&'static str>, Vec<(&'static str, &'static str)>) {
    match entity {
        "jobs" => (
            vec![
                "lead",
                "estimating",
                "proposed",
                "contracted",
                "scheduled",
                "in_progress",
                "punch",
                "complete",
                "closed",
                "cancelled",
            ],
            vec![
                ("lead", "estimating"),
                ("lead", "cancelled"),
                ("estimating", "proposed"),
                ("estimating", "cancelled"),
                ("proposed", "contracted"),
                ("proposed", "cancelled"),
                ("contracted", "scheduled"),
                ("contracted", "cancelled"),
                ("scheduled", "in_progress"),
                ("scheduled", "cancelled"),
                ("in_progress", "punch"),
                ("in_progress", "cancelled"),
                ("punch", "complete"),
                ("punch", "cancelled"),
                ("complete", "closed"),
            ],
        ),
        "leads" => (
            vec!["open", "won", "lost"],
            vec![("open", "won"), ("open", "lost"), ("won", "lost")],
        ),
        "estimates" => (
            vec!["draft", "approved", "superseded"],
            vec![("draft", "approved"), ("approved", "superseded")],
        ),
        "client_proposals" | "proposals" => (
            vec!["draft", "sent", "accepted", "declined", "expired"],
            vec![
                ("draft", "sent"),
                ("sent", "accepted"),
                ("sent", "declined"),
                ("sent", "expired"),
            ],
        ),
        "contracts" => (vec!["draft", "signed"], vec![("draft", "signed")]),
        "work_orders" => (vec!["draft", "issued"], vec![("draft", "issued")]),
        "invoices" => (
            vec!["draft", "sent", "partially_paid", "paid", "void"],
            vec![
                ("draft", "sent"),
                ("sent", "partially_paid"),
                ("sent", "paid"),
                ("partially_paid", "paid"),
                ("draft", "void"),
                ("sent", "void"),
            ],
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// True when the built-in job table allows the move.
pub fn job_workflow_allows(from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    builtin_workflow("jobs").1.iter().any(|(a, b)| *a == from && *b == to)
}

/// True when a stored transition exists.
pub fn transition_allowed(transitions: &[(String, String)], from: &str, to: &str) -> bool {
    from == to || transitions.iter().any(|(a, b)| a == from && b == to)
}

/// Evaluate a guard expression. Empty guards pass.
pub fn evaluate_guard(expression: Option<&str>, message: Option<&str>, ctx: &GuardContext) -> TransitionDecision {
    let Some(expression) = expression.filter(|text| !text.trim().is_empty()) else {
        return TransitionDecision::Allow;
    };
    let mut formula = Context::new();
    for (key, value) in &ctx.fields {
        formula.set(key.clone(), json_to_formula(value));
    }
    match eval(expression, &formula) {
        FormulaValue::Bool(true) => TransitionDecision::Allow,
        FormulaValue::Bool(false) => TransitionDecision::Blocked(
            message
                .filter(|text| !text.is_empty())
                .unwrap_or("guard blocked this transition")
                .to_string(),
        ),
        FormulaValue::Error(err) => TransitionDecision::Blocked(err.message),
        other => {
            if other.display() == "true" || other.display() == "1" {
                TransitionDecision::Allow
            } else {
                TransitionDecision::Blocked(
                    message
                        .filter(|text| !text.is_empty())
                        .unwrap_or("guard blocked this transition")
                        .to_string(),
                )
            }
        }
    }
}

fn json_to_formula(value: &Value) -> FormulaValue {
    match value {
        Value::Bool(v) => FormulaValue::Bool(*v),
        Value::Number(n) => FormulaValue::Number(n.to_string().parse().unwrap_or_default()),
        Value::String(text) => FormulaValue::Text(text.clone()),
        _ => FormulaValue::Text(value.to_string()),
    }
}
