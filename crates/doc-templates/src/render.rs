use ca_formula::{Context, Value, eval};
use serde_json::Value as Json;

use crate::merge::{MergeContext, ResolveMode, format_currency_minor, resolve_text};
use crate::model::{Block, Template, TemplateError, validate_template};

/// Rendered plain-text document used by PDF and DOCX writers.
#[derive(Clone, Debug)]
pub struct RenderedDocument {
    /// Title.
    pub title: String,
    /// Header.
    pub header: String,
    /// Footer.
    pub footer: String,
    /// Body lines.
    pub lines: Vec<String>,
    /// Missing required fields.
    pub missing: Vec<String>,
}

/// Build detail-level line rows from proposal JSON.
pub fn detail_lines(detail_level: &str, proposal: &Json) -> Vec<Vec<String>> {
    let lines = proposal["lines"].as_array().cloned().unwrap_or_default();
    match detail_level {
        "lump_sum" => vec![vec![
            "Project total".into(),
            format_currency_minor(proposal["total_minor"].as_i64().unwrap_or(0)),
        ]],
        "phase" => {
            let mut sections: Vec<(String, i64)> = Vec::new();
            for line in &lines {
                let name = line["section_name"].as_str().unwrap_or("General").to_string();
                let amount = line["extended_price_minor"].as_i64().unwrap_or(0);
                if let Some(existing) = sections.iter_mut().find(|(section, _)| section == &name) {
                    existing.1 += amount;
                } else {
                    sections.push((name, amount));
                }
            }
            if sections.is_empty() {
                sections.push(("General".into(), proposal["total_minor"].as_i64().unwrap_or(0)));
            }
            sections
                .into_iter()
                .map(|(name, amount)| vec![name, format_currency_minor(amount)])
                .collect()
        }
        _ => lines
            .iter()
            .map(|line| {
                vec![
                    line["description"].as_str().unwrap_or("").to_string(),
                    line["quantity"].as_str().unwrap_or("1").to_string(),
                    line["unit"].as_str().unwrap_or("ea").to_string(),
                    format_currency_minor(line["unit_price_minor"].as_i64().unwrap_or(0)),
                    format_currency_minor(line["extended_price_minor"].as_i64().unwrap_or(0)),
                ]
            })
            .collect(),
    }
}

/// Render a template against merge fields and proposal data.
pub fn render_template(
    template: &Template,
    merge: &MergeContext,
    proposal: &Json,
    mode: ResolveMode,
) -> Result<RenderedDocument, TemplateError> {
    validate_template(template)?;
    let mut lines = Vec::new();
    let mut missing = Vec::new();
    let header = resolve_text(&template.header, merge, mode)?;
    let footer = resolve_text(&template.footer, merge, mode)?;
    collect_missing(&header, &mut missing);
    collect_missing(&footer, &mut missing);
    let detail = merge.get("detail_level").unwrap_or("itemized");
    for block in &template.blocks {
        if !visible(block_show_if(block), merge) {
            continue;
        }
        match block {
            Block::Text { text, required, .. } => {
                let mut local = merge.clone();
                local.required.extend(required.iter().cloned());
                let rendered = resolve_text(text, &local, mode)?;
                collect_missing(&rendered, &mut missing);
                lines.push(rendered);
            }
            Block::RichText { paragraphs, .. } => {
                for paragraph in paragraphs {
                    let rendered = resolve_text(paragraph, merge, mode)?;
                    collect_missing(&rendered, &mut missing);
                    lines.push(rendered);
                }
            }
            Block::Image { src, .. } => {
                let label = if src.is_empty() {
                    merge.get("company.logo").unwrap_or("Company logo").to_string()
                } else {
                    resolve_text(src, merge, mode)?
                };
                lines.push(format!("[Logo] {label}"));
            }
            Block::Table { headers, .. } => {
                lines.push(headers.join(" | "));
            }
            Block::LineItems { hide_unit_prices, .. } => {
                let hide = *hide_unit_prices || detail == "lump_sum";
                let rows = detail_lines(detail, proposal);
                if hide {
                    lines.push("Description | Amount".into());
                    for row in rows {
                        if row.len() >= 5 {
                            lines.push(format!("{} | {}", row[0], row[4]));
                        } else if row.len() >= 2 {
                            lines.push(format!("{} | {}", row[0], row[1]));
                        }
                    }
                } else if detail == "itemized" {
                    lines.push("Description | Qty | Unit | Unit price | Amount".into());
                    for row in rows {
                        lines.push(row.join(" | "));
                    }
                } else {
                    lines.push("Section | Amount".into());
                    for row in rows {
                        lines.push(row.join(" | "));
                    }
                }
            }
            Block::Totals { .. } => {
                lines.push(format!(
                    "Subtotal {}",
                    format_currency_minor(proposal["subtotal_minor"].as_i64().unwrap_or(0))
                ));
                lines.push(format!(
                    "Tax {}",
                    format_currency_minor(proposal["tax_minor"].as_i64().unwrap_or(0))
                ));
                lines.push(format!(
                    "Total {}",
                    format_currency_minor(proposal["total_minor"].as_i64().unwrap_or(0))
                ));
            }
            Block::Signature { role, .. } => {
                let role = if role.is_empty() { "Client" } else { role };
                lines.push(format!("Signature ({role}): ______________________"));
            }
            Block::PageBreak => lines.push("\u{000c}".into()),
            Block::Spacer { height } => {
                let _ = height;
                lines.push(String::new());
            }
        }
    }
    if template.client_document {
        lines.retain(|line| {
            let lower = line.to_ascii_lowercase();
            !lower.contains("unit cost") && !lower.contains("internal cost") && !lower.contains("margin")
        });
    }
    if mode == ResolveMode::Finalize {
        for key in &merge.required {
            if merge.get(key).is_none_or(|value| value.is_empty()) {
                return Err(TemplateError::Invalid(format!("missing required field {key}")));
            }
        }
    }
    Ok(RenderedDocument {
        title: template.name.clone(),
        header,
        footer,
        lines,
        missing,
    })
}

fn block_show_if(block: &Block) -> Option<&str> {
    match block {
        Block::Text { show_if, .. }
        | Block::RichText { show_if, .. }
        | Block::Image { show_if, .. }
        | Block::Table { show_if, .. }
        | Block::LineItems { show_if, .. }
        | Block::Totals { show_if, .. }
        | Block::Signature { show_if, .. } => show_if.as_deref(),
        Block::PageBreak | Block::Spacer { .. } => None,
    }
}

fn visible(show_if: Option<&str>, merge: &MergeContext) -> bool {
    let Some(expr) = show_if.filter(|value| !value.is_empty()) else {
        return true;
    };
    let rewritten = expr.replace("==", "=").replace("detail_level", "[detail_level]");
    let mut ctx = Context::new();
    for (key, value) in &merge.fields {
        ctx.set(key, Value::Text(value.clone()));
        ctx.set(format!("[{key}]"), Value::Text(value.clone()));
    }
    match eval(&rewritten, &ctx) {
        Value::Bool(flag) => flag,
        Value::Error(_) => false,
        other => other.display() != "false" && other.display() != "0",
    }
}

fn collect_missing(text: &str, missing: &mut Vec<String>) {
    let mut rest = text;
    while let Some(start) = rest.find("[[missing:") {
        let after = &rest[start + 10..];
        if let Some(end) = after.find("]]") {
            missing.push(after[..end].to_string());
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
}
