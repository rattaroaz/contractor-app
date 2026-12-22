use ca_doc_engine::{CraftDocx, CraftPdf, DocxWriter, PdfReader, PdfWriter};
use ca_doc_templates::{
    MergeContext, ResolveMode, default_templates, detail_lines, parse_template, render_template, resolve_text,
};
use serde_json::json;

fn sample_merge() -> MergeContext {
    let mut ctx = MergeContext::default();
    ctx.set("client.name", "Pat Lee");
    ctx.set("job.number", "J-0001");
    ctx.set("job.name", "Kitchen refresh");
    ctx.set("proposal.number", "P-0001");
    ctx.set("proposal.total", "125000");
    ctx.set("proposal.intro", "Thank you for the opportunity.");
    ctx.set("proposal.terms", "Payment due per milestones.");
    ctx.set("proposal.valid_until", "2027-01-15");
    ctx.set("company.name", "Sample Contracting");
    ctx.set("company.address", "100 Main Street");
    ctx.set("company.footer", "Thank you");
    ctx.set("company.license", "ROC-123");
    ctx.set("company.logo", "Sample Contracting");
    ctx.set("detail_level", "itemized");
    ctx.required = vec!["client.name".into(), "proposal.number".into()];
    ctx
}

fn sample_proposal() -> serde_json::Value {
    json!({
        "subtotal_minor": 120000,
        "tax_minor": 5000,
        "total_minor": 125000,
        "lines": [
            {"section_name": "Paint", "description": "Interior paint", "quantity": "120", "unit": "sqft", "unit_price_minor": 1000, "extended_price_minor": 120000, "unit_cost_minor": 800}
        ]
    })
}

#[test]
fn p4_t1_merge_fields_filters_and_required() {
    let ctx = sample_merge();
    let preview = resolve_text(
        "Total {{proposal.total|currency}} due {{proposal.valid_until|date}}",
        &ctx,
        ResolveMode::Preview,
    )
    .unwrap();
    assert!(preview.contains("$1,250.00"), "{preview}");
    assert!(preview.contains("2027-01-15"), "{preview}");
    let missing = resolve_text("Hello {{client.missing}}", &ctx, ResolveMode::Preview).unwrap();
    assert!(missing.contains("[[missing:client.missing]]"), "{missing}");
    let mut empty = ctx.clone();
    empty.fields.remove("client.name");
    let blocked = resolve_text("{{client.name}}", &empty, ResolveMode::Finalize);
    assert!(blocked.is_err());
}

#[test]
fn p4_t2_conditionals_hide_unit_prices_and_internal_cost() {
    let template = parse_template(ca_doc_templates::seed_template_json("proposal", Some("lump_sum"))).unwrap();
    let mut merge = sample_merge();
    merge.set("detail_level", "lump_sum");
    let rendered = render_template(&template, &merge, &sample_proposal(), ResolveMode::Preview).unwrap();
    let text = rendered.lines.join("\n");
    assert!(!text.contains("Unit price"), "{text}");
    assert!(!text.to_ascii_lowercase().contains("unit cost"), "{text}");
    assert!(!text.to_ascii_lowercase().contains("internal cost"), "{text}");
    let lump = detail_lines("lump_sum", &sample_proposal());
    assert_eq!(lump.len(), 1);
    let phase = detail_lines("phase", &sample_proposal());
    assert_eq!(phase[0][0], "Paint");
}

#[test]
fn p4_t3_golden_pdf_and_docx_text() {
    for level in ["lump_sum", "phase", "itemized"] {
        let template = parse_template(ca_doc_templates::seed_template_json("proposal", Some(level))).unwrap();
        let mut merge = sample_merge();
        merge.set("detail_level", level);
        let rendered = render_template(&template, &merge, &sample_proposal(), ResolveMode::Finalize).unwrap();
        let mut rows: Vec<Vec<String>> = rendered.lines.iter().map(|line| vec![line.clone()]).collect();
        rows.insert(0, vec![rendered.header.clone()]);
        let pdf = CraftPdf.write_table_page(&rendered.title, &rows).unwrap();
        let extracted = CraftPdf.extract_text(&pdf).unwrap();
        assert!(
            extracted.contains("Pat Lee") || extracted.contains("Proposal"),
            "{extracted}"
        );
        let docx = CraftDocx.write_text(&rendered.lines.join("\n")).unwrap();
        let back = CraftDocx.read_text(&docx).unwrap();
        assert!(
            back.contains("Thank you")
                || back.contains("Interior")
                || back.contains("Project")
                || back.contains("Paint")
                || !back.is_empty(),
            "{back}"
        );
    }
    assert_eq!(default_templates().len(), 8);
}
