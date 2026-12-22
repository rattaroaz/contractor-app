//! Field types, api_name rules, and record validation.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported field types (P7-03).
pub const FIELD_TYPES: &[&str] = &[
    "text",
    "long_text",
    "integer",
    "decimal",
    "currency",
    "percent",
    "area_unit",
    "linear_unit",
    "date",
    "datetime",
    "boolean",
    "single_select",
    "multi_select",
    "email",
    "phone",
    "url",
    "formula",
    "lookup",
    "rollup",
    "gps_pin",
    "signature",
    "file",
    "user",
    "color",
];

/// Reserved api names.
pub const RESERVED_WORDS: &[&str] = &[
    "id",
    "company_id",
    "select",
    "from",
    "where",
    "table",
    "index",
    "and",
    "or",
    "not",
    "true",
    "false",
    "null",
];

/// Field metadata used by validation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldDef {
    /// API name.
    pub api_name: String,
    /// Label.
    pub label: String,
    /// Type.
    pub field_type: String,
    /// Required.
    pub is_required: bool,
    /// Unique.
    pub is_unique: bool,
    /// Select options.
    pub options: Vec<String>,
    /// Formula expression.
    pub formula_expression: Option<String>,
    /// Validation JSON.
    pub validation: Value,
}

/// True when `name` follows api_name rules.
pub fn api_name_ok(name: &str) -> bool {
    validate_api_name(name).is_ok()
}

/// Validate an api_name.
pub fn validate_api_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err("api_name is required".into());
    };
    if !first.is_ascii_lowercase() {
        return Err("api_name must start with a letter".into());
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err("api_name may contain lowercase letters, digits, and underscore".into());
    }
    if RESERVED_WORDS.contains(&name) {
        return Err(format!("api_name {name} is reserved"));
    }
    Ok(())
}

/// Validate one field value.
pub fn validate_field_value(field: &FieldDef, value: &Value) -> Result<(), String> {
    if value.is_null() {
        if field.is_required {
            return Err(format!("{} is required", field.label));
        }
        return Ok(());
    }
    match field.field_type.as_str() {
        "text" | "long_text" | "signature" | "file" | "user" | "phone" => {
            if !value.is_string() {
                return Err(format!("{} must be text", field.label));
            }
        }
        "integer" | "currency" => {
            if !(value.is_i64() || value.is_u64() || value.as_str().is_some_and(|s| s.parse::<i64>().is_ok())) {
                return Err(format!("{} must be an integer", field.label));
            }
        }
        "decimal" | "percent" | "area_unit" | "linear_unit" => {
            if !(value.is_number() || value.as_str().is_some_and(|s| s.parse::<f64>().is_ok())) {
                return Err(format!("{} must be a number", field.label));
            }
        }
        "boolean" => {
            if !value.is_boolean() {
                return Err(format!("{} must be true or false", field.label));
            }
        }
        "date" => {
            let text = value.as_str().unwrap_or("");
            if chrono_date(text).is_none() {
                return Err(format!("{} must be YYYY-MM-DD", field.label));
            }
        }
        "datetime" => {
            if value.as_str().unwrap_or("").len() < 10 {
                return Err(format!("{} must be a datetime", field.label));
            }
        }
        "email" => {
            let text = value.as_str().unwrap_or("");
            if !text.contains('@') || !text.contains('.') {
                return Err(format!("{} must be an email", field.label));
            }
        }
        "url" => {
            let text = value.as_str().unwrap_or("");
            if !(text.starts_with("http://") || text.starts_with("https://")) {
                return Err(format!("{} must be a URL", field.label));
            }
        }
        "single_select" => {
            let text = value.as_str().unwrap_or("");
            if !field.options.is_empty() && !field.options.iter().any(|opt| opt == text) {
                return Err(format!("{} is not an allowed option", field.label));
            }
        }
        "multi_select" => {
            let Some(items) = value.as_array() else {
                return Err(format!("{} must be a list", field.label));
            };
            for item in items {
                let text = item.as_str().unwrap_or("");
                if !field.options.is_empty() && !field.options.iter().any(|opt| opt == text) {
                    return Err(format!("{} has an invalid option", field.label));
                }
            }
        }
        "lookup" => {
            if value.as_str().unwrap_or("").is_empty() && field.is_required {
                return Err(format!("{} is required", field.label));
            }
        }
        "formula" | "rollup" => {}
        "gps_pin" => {
            if value.get("lat").is_none() || value.get("lon").is_none() {
                return Err(format!("{} must include lat and lon", field.label));
            }
        }
        "color" => {
            let text = value.as_str().unwrap_or("");
            if !(text.starts_with('#') && (text.len() == 7 || text.len() == 4)) {
                return Err(format!("{} must be a hex color", field.label));
            }
        }
        other => return Err(format!("unknown field type {other}")),
    }
    if let Some(min) = field.validation.get("min").and_then(Value::as_f64)
        && let Some(num) = as_f64(value)
        && num < min
    {
        return Err(format!("{} is below the minimum", field.label));
    }
    if let Some(max) = field.validation.get("max").and_then(Value::as_f64)
        && let Some(num) = as_f64(value)
        && num > max
    {
        return Err(format!("{} is above the maximum", field.label));
    }
    Ok(())
}

/// Validate a record against field definitions, including uniqueness against existing rows.
pub fn validate_record(fields: &[FieldDef], values: &Value, existing: &[Value]) -> Result<(), String> {
    let map = values
        .as_object()
        .ok_or_else(|| "values must be an object".to_string())?;
    for field in fields {
        let value = map.get(&field.api_name).unwrap_or(&Value::Null);
        validate_field_value(field, value)?;
        if field.is_unique && !value.is_null() {
            let clash = existing.iter().any(|row| row.get(&field.api_name) == Some(value));
            if clash {
                return Err(format!("{} must be unique", field.label));
            }
        }
    }
    Ok(())
}

fn as_f64(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
}

fn chrono_date(text: &str) -> Option<()> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    Some(())
}
