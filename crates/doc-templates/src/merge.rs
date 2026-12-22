use std::collections::BTreeMap;

use crate::model::TemplateError;

/// Preview shows placeholders; finalize blocks missing required fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolveMode {
    /// Preview: missing fields become `[[missing:field]]`.
    Preview,
    /// Finalize: missing required fields fail.
    Finalize,
}

/// Values available to merge fields.
#[derive(Clone, Debug, Default)]
pub struct MergeContext {
    /// Flat `client.name` style keys.
    pub fields: BTreeMap<String, String>,
    /// Required keys for finalization.
    pub required: Vec<String>,
}

impl MergeContext {
    /// Insert a field.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.fields.insert(key.into(), value.into());
    }

    /// Read a field.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }
}

/// Format minor units as `$1,234.56`.
pub fn format_currency_minor(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let digits = (abs / 100).to_string();
    let mut grouped = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{sign}${grouped}.{:02}", abs % 100)
}

/// Resolve `{{field}}` and `{{field|filter}}` placeholders.
pub fn resolve_text(source: &str, ctx: &MergeContext, mode: ResolveMode) -> Result<String, TemplateError> {
    let mut out = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(TemplateError::Invalid("unclosed merge field".into()));
        };
        let token = after[..end].trim();
        out.push_str(&resolve_token(token, ctx, mode)?);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn resolve_token(token: &str, ctx: &MergeContext, mode: ResolveMode) -> Result<String, TemplateError> {
    let (name, filter) = match token.split_once('|') {
        Some((name, filter)) => (name.trim(), Some(filter.trim())),
        None => (token, None),
    };
    match ctx.get(name) {
        Some(value) if !value.is_empty() => Ok(apply_filter(value, filter)),
        _ => {
            let required = ctx.required.iter().any(|key| key == name);
            if mode == ResolveMode::Finalize && required {
                Err(TemplateError::Invalid(format!("missing required field {name}")))
            } else {
                Ok(format!("[[missing:{name}]]"))
            }
        }
    }
}

fn apply_filter(value: &str, filter: Option<&str>) -> String {
    match filter {
        Some("currency") => {
            if let Ok(minor) = value.parse::<i64>() {
                format_currency_minor(minor)
            } else if value.starts_with('$') {
                value.to_string()
            } else if let Ok(amount) = value.parse::<f64>() {
                format_currency_minor((amount * 100.0).round() as i64)
            } else {
                value.to_string()
            }
        }
        Some("percent") => {
            if let Ok(number) = value.parse::<f64>() {
                if number.abs() <= 1.0 {
                    format!("{:.2}%", number * 100.0)
                } else {
                    format!("{number:.2}%")
                }
            } else {
                value.to_string()
            }
        }
        Some("number") => {
            if let Ok(number) = value.parse::<f64>() {
                format!("{number:.2}")
            } else {
                value.to_string()
            }
        }
        Some("date") => value.chars().take(10).collect(),
        _ => value.to_string(),
    }
}
