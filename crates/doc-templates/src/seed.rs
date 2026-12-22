/// Default template JSON bodies copied into `document_templates` on first use.
pub fn default_templates() -> Vec<(&'static str, &'static str, &'static str, Option<&'static str>)> {
    vec![
        (
            "Proposal lump sum",
            "proposal",
            include_str!("../templates/proposal_lump_sum.json"),
            Some("lump_sum"),
        ),
        (
            "Proposal phase",
            "proposal",
            include_str!("../templates/proposal_phase.json"),
            Some("phase"),
        ),
        (
            "Proposal itemized",
            "proposal",
            include_str!("../templates/proposal_itemized.json"),
            Some("itemized"),
        ),
        ("Contract", "contract", include_str!("../templates/contract.json"), None),
        (
            "Change order",
            "change_order",
            include_str!("../templates/change_order.json"),
            None,
        ),
        (
            "Sub work order",
            "sub_work_order",
            include_str!("../templates/sub_work_order.json"),
            None,
        ),
        (
            "Purchase order",
            "purchase_order",
            include_str!("../templates/purchase_order.json"),
            None,
        ),
        ("Invoice", "invoice", include_str!("../templates/invoice.json"), None),
    ]
}

/// Look up one seed body.
pub fn seed_template_json(kind: &str, detail_level: Option<&str>) -> &'static str {
    default_templates()
        .into_iter()
        .find(|(_, template_kind, _, level)| *template_kind == kind && *level == detail_level)
        .map(|(_, _, body, _)| body)
        .unwrap_or(include_str!("../templates/proposal_itemized.json"))
}
