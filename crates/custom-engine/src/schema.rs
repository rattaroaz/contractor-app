//! Self-describing JSON Schemas for agents.

use serde_json::{Map, Value, json};

use crate::fields::FieldDef;

/// Built-in entities registered in metadata.
pub fn list_builtin_entities() -> &'static [(&'static str, &'static str, &'static str)] {
    &[
        ("accounts", "Account", "Accounts"),
        ("sites", "Site", "Sites"),
        ("contacts", "Contact", "Contacts"),
        ("leads", "Lead", "Leads"),
        ("jobs", "Job", "Jobs"),
        ("estimates", "Estimate", "Estimates"),
        ("client_proposals", "Proposal", "Proposals"),
        ("contracts", "Contract", "Contracts"),
        ("change_orders", "Change order", "Change orders"),
        ("work_orders", "Work order", "Work orders"),
        ("purchase_orders", "Purchase order", "Purchase orders"),
        ("invoices", "Invoice", "Invoices"),
        ("subcontractors", "Subcontractor", "Subcontractors"),
        ("tasks", "Task", "Tasks"),
        ("documents", "Document", "Documents"),
    ]
}

/// Build a JSON Schema for an entity.
pub fn describe_entity_schema(
    api_name: &str,
    label: &str,
    fields: &[FieldDef],
    hidden: &[String],
    guidance: &str,
) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    properties.insert("id".into(), json!({"type": "string", "readOnly": true}));
    for field in fields {
        if hidden.iter().any(|name| name == &field.api_name) {
            continue;
        }
        let mut prop = json_type(&field.field_type);
        if let Some(obj) = prop.as_object_mut() {
            obj.insert("title".into(), json!(field.label));
            if field.field_type == "formula" || field.field_type == "rollup" {
                obj.insert("readOnly".into(), json!(true));
            }
            if !field.options.is_empty() {
                obj.insert("enum".into(), json!(field.options));
            }
            if field.is_unique {
                obj.insert("unique".into(), json!(true));
            }
        }
        if field.is_required {
            required.push(json!(field.api_name));
        }
        properties.insert(field.api_name.clone(), prop);
    }
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": label,
        "api_name": api_name,
        "type": "object",
        "properties": properties,
        "required": required,
        "description": guidance,
        "additionalProperties": true
    })
}

/// Minimal JSON Schema validator for published entity schemas.
pub fn json_schema_accepts(schema: &Value, instance: &Value) -> Result<(), String> {
    let Some(obj) = instance.as_object() else {
        return Err("record must be an object".into());
    };
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for key in required {
            let name = key.as_str().unwrap_or("");
            if !obj.contains_key(name) || obj.get(name) == Some(&Value::Null) {
                return Err(format!("{name} is required"));
            }
        }
    }
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for (name, spec) in props {
            let Some(value) = obj.get(name) else {
                continue;
            };
            if value.is_null() {
                continue;
            }
            if let Some(expected) = spec.get("type").and_then(Value::as_str) {
                let ok = match expected {
                    "string" => value.is_string(),
                    "integer" => value.is_i64() || value.is_u64(),
                    "number" => value.is_number(),
                    "boolean" => value.is_boolean(),
                    "array" => value.is_array(),
                    "object" => value.is_object(),
                    _ => true,
                };
                if !ok {
                    return Err(format!("{name} has the wrong type"));
                }
            }
            if let Some(options) = spec.get("enum").and_then(Value::as_array)
                && !options.iter().any(|opt| opt == value)
            {
                return Err(format!("{name} is not an allowed option"));
            }
        }
    }
    Ok(())
}

fn json_type(field_type: &str) -> Value {
    match field_type {
        "integer" | "currency" => json!({"type": "integer"}),
        "decimal" | "percent" | "area_unit" | "linear_unit" => json!({"type": "number"}),
        "boolean" => json!({"type": "boolean"}),
        "multi_select" => json!({"type": "array", "items": {"type": "string"}}),
        "gps_pin" => json!({"type": "object"}),
        "formula" | "rollup" => json!({"type": ["string", "number", "boolean", "null"]}),
        _ => json!({"type": "string"}),
    }
}
