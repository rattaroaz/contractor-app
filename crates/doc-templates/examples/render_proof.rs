use ca_doc_engine::{CraftPdf, PdfReader, PdfWriter};
use ca_doc_templates::{MergeContext, ResolveMode, parse_template, render_template, seed_template_json};
use serde_json::json;

fn main() {
    let template = parse_template(seed_template_json("proposal", Some("itemized"))).unwrap();
    let mut merge = MergeContext::default();
    merge.set("client.name", "Desert Home");
    merge.set("job.number", "J-0001");
    merge.set("job.name", "Kitchen refresh");
    merge.set("proposal.number", "P-0001");
    merge.set("proposal.intro", "Thank you for the opportunity to propose this work.");
    merge.set("proposal.terms", "Payment is due according to the milestone schedule.");
    merge.set("proposal.valid_until", "2027-01-31");
    merge.set("company.name", "Sample Contracting");
    merge.set("detail_level", "itemized");
    merge.required = vec!["client.name".into(), "proposal.number".into()];
    let proposal = json!({
        "subtotal_minor": 14025,
        "tax_minor": 1122,
        "total_minor": 16550,
        "lines": [{
            "section_name": "Paint",
            "description": "Interior paint",
            "quantity": "120",
            "unit": "sqft",
            "unit_price_minor": 117,
            "extended_price_minor": 14025
        }]
    });
    let rendered = render_template(&template, &merge, &proposal, ResolveMode::Finalize).unwrap();
    let pdf = CraftPdf.write_lines(&rendered.title, &rendered.lines).unwrap();
    let out = std::env::args().nth(1).expect("output path");
    std::fs::write(&out, &pdf).unwrap();
    let text = CraftPdf.extract_text(&pdf).unwrap();
    println!("{text}");
}
