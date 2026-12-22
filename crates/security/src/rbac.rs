//! System roles and default permission keys.

/// System role names seeded for every company.
pub const SYSTEM_ROLES: &[&str] = &[
    "Owner/Admin",
    "Office Manager",
    "Estimator",
    "Project Manager",
    "Field Lead",
    "Crew",
    "Accounting",
    "Read-only",
];

const ENTITIES: &[&str] = &[
    "accounts",
    "contacts",
    "sites",
    "leads",
    "jobs",
    "estimates",
    "invoices",
    "custom_records",
];

const ACTIONS: &[&str] = &["view", "create", "edit", "delete", "approve", "export"];

/// Role names.
pub fn role_names() -> &'static [&'static str] {
    SYSTEM_ROLES
}

/// Default permission keys for a system role.
pub fn permissions_for_role(role: &str) -> Vec<String> {
    let mut keys = Vec::new();
    match role {
        "Owner/Admin" => {
            for entity in ENTITIES {
                for action in ACTIONS {
                    keys.push(format!("{entity}.{action}"));
                }
            }
            keys.extend(
                [
                    "financials.view_margins",
                    "payroll.view_pay_rates",
                    "admin.manage_users",
                    "admin.manage_customization",
                    "sync.manage",
                ]
                .into_iter()
                .map(str::to_string),
            );
        }
        "Office Manager" => {
            for entity in ENTITIES {
                for action in ["view", "create", "edit", "export"] {
                    keys.push(format!("{entity}.{action}"));
                }
            }
            keys.push("financials.view_margins".into());
            keys.push("admin.manage_users".into());
        }
        "Estimator" => {
            for entity in [
                "accounts",
                "contacts",
                "sites",
                "leads",
                "jobs",
                "estimates",
                "custom_records",
            ] {
                for action in ["view", "create", "edit"] {
                    keys.push(format!("{entity}.{action}"));
                }
            }
            keys.push("financials.view_margins".into());
        }
        "Project Manager" => {
            for entity in ["accounts", "contacts", "sites", "jobs", "estimates", "custom_records"] {
                for action in ["view", "create", "edit", "approve"] {
                    keys.push(format!("{entity}.{action}"));
                }
            }
            keys.push("financials.view_margins".into());
        }
        "Field Lead" => {
            for entity in ["jobs", "sites", "custom_records"] {
                keys.push(format!("{entity}.view"));
                keys.push(format!("{entity}.edit"));
            }
        }
        "Crew" => {
            keys.push("jobs.view".into());
            keys.push("custom_records.view".into());
        }
        "Accounting" => {
            for entity in ["invoices", "accounts", "jobs"] {
                for action in ["view", "create", "edit", "export"] {
                    keys.push(format!("{entity}.{action}"));
                }
            }
            keys.push("financials.view_margins".into());
            keys.push("payroll.view_pay_rates".into());
        }
        "Read-only" => {
            for entity in ENTITIES {
                keys.push(format!("{entity}.view"));
            }
        }
        _ => {}
    }
    keys.sort();
    keys.dedup();
    keys
}

/// Default field access. Field Lead cannot see margins or pay rates.
pub fn field_access_for_role(role: &str, entity: &str, field: &str) -> &'static str {
    let sensitive = matches!(
        field,
        "margin_pct" | "margin_minor" | "pay_rate_minor" | "base_rate_minor" | "burden_pct"
    );
    if sensitive && matches!(role, "Field Lead" | "Crew" | "Read-only") {
        return "hidden";
    }
    if matches!(role, "Read-only" | "Crew") {
        return "read";
    }
    let _ = entity;
    "edit"
}
