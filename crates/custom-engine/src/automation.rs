//! Automation triggers, conditions, and loop prevention.

use serde_json::Value;

/// Maximum cascade depth.
pub const MAX_CASCADE_DEPTH: i64 = 5;

/// Supported trigger kinds.
pub fn trigger_kinds() -> &'static [&'static str] {
    &[
        "record_created",
        "record_updated",
        "field_changed",
        "state_changed",
        "schedule",
        "date_reached",
        "overdue_timer",
        "webhook_received",
        "manual",
    ]
}

/// Supported action kinds.
pub fn action_kinds() -> &'static [&'static str] {
    &[
        "create_record",
        "update_fields",
        "create_task",
        "create_work_order",
        "send_email",
        "send_sms",
        "generate_pdf",
        "post_webhook",
        "request_approval",
        "transition_state",
        "ask_agent",
    ]
}

/// Compile an AND/OR condition group into a formula expression.
pub fn compile_condition(condition: &Value) -> String {
    if let Some(expr) = condition.get("formula").and_then(Value::as_str) {
        return expr.to_string();
    }
    let join = if condition.get("op").and_then(Value::as_str) == Some("or") {
        " or "
    } else {
        " and "
    };
    let Some(rules) = condition.get("rules").and_then(Value::as_array) else {
        return "true".into();
    };
    if rules.is_empty() {
        return "true".into();
    }
    let parts: Vec<String> = rules
        .iter()
        .map(|rule| {
            if rule.get("rules").is_some() {
                format!("({})", compile_condition(rule))
            } else {
                let field = rule.get("field").and_then(Value::as_str).unwrap_or("value");
                let cmp = rule.get("cmp").and_then(Value::as_str).unwrap_or("=");
                let value = rule.get("value").cloned().unwrap_or(Value::Null);
                let rendered = match value {
                    Value::String(text) => format!("\"{text}\""),
                    other => other.to_string(),
                };
                format!("[{field}] {cmp} {rendered}")
            }
        })
        .collect();
    parts.join(join)
}

/// Detect a cycle in automation name pairs (source, target).
pub fn detect_cycle(edges: &[(String, String)]) -> Option<Vec<String>> {
    for (start, _) in edges {
        let mut stack = vec![start.clone()];
        let mut seen = Vec::new();
        while let Some(node) = stack.pop() {
            if seen.contains(&node) {
                seen.push(node);
                return Some(seen);
            }
            seen.push(node.clone());
            for (from, to) in edges {
                if from == &node {
                    stack.push(to.clone());
                }
            }
            if seen.len() > 32 {
                break;
            }
        }
    }
    None
}

/// True when this run should be skipped as a duplicate.
pub fn should_dedupe(existing_keys: &[String], key: &str) -> bool {
    existing_keys.iter().any(|item| item == key)
}
