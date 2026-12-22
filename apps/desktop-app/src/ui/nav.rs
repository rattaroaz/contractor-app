//! Grouped sidebar model. Default first-run items stay at or below 18.

use super::theme::Icon;
use crate::app::Section;

/// One clickable sidebar row.
#[derive(Clone, Copy, Debug)]
pub struct NavItem {
    /// Destination section.
    pub section: Section,
    /// Visible label.
    pub label: &'static str,
    /// Painter icon.
    pub icon: Icon,
}

/// Top-level group.
#[derive(Clone, Copy, Debug)]
pub struct NavGroup {
    /// Uppercase section label.
    pub title: &'static str,
    /// Rows in the group.
    pub items: &'static [NavItem],
    /// Collapsed until the user opens Tools & Admin.
    #[allow(dead_code)]
    pub collapsed_by_default: bool,
}

/// Tools & Admin rows, including the nested Advanced drawer trigger handled by the shell.
pub const TOOLS_ITEMS: &[NavItem] = &[
    NavItem {
        section: Section::Catalog,
        label: "Catalog",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Takeoff,
        label: "Takeoff",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Signatures,
        label: "Signatures",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Print,
        label: "Print",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Portals,
        label: "Portals",
        icon: Icon::People,
    },
    NavItem {
        section: Section::Integrations,
        label: "Integrations",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Import,
        label: "Import",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Backup,
        label: "Backup",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::UsersRoles,
        label: "Users & Roles",
        icon: Icon::People,
    },
    NavItem {
        section: Section::Security,
        label: "Security",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Updates,
        label: "Updates",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Licenses,
        label: "Licenses",
        icon: Icon::Doc,
    },
];

/// Nested Advanced / Platform drawer.
pub const ADVANCED_ITEMS: &[NavItem] = &[
    NavItem {
        section: Section::Customize,
        label: "Custom entities",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Records,
        label: "Records",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Workflows,
        label: "Workflows",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Automations,
        label: "Automations",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Forms,
        label: "Forms",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Views,
        label: "Views",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Formulas,
        label: "Formulas",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Designer,
        label: "Designer",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Plugins,
        label: "Plugins",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Packs,
        label: "Trade packs",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::Workspace,
        label: "Workspace",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Audit,
        label: "Audit",
        icon: Icon::Doc,
    },
    NavItem {
        section: Section::ServerConnection,
        label: "Server Connection",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Migrate,
        label: "Migrate",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Conflicts,
        label: "Conflicts",
        icon: Icon::Tools,
    },
    NavItem {
        section: Section::Duplicates,
        label: "Duplicates",
        icon: Icon::People,
    },
    NavItem {
        section: Section::Review,
        label: "Review Queue",
        icon: Icon::Tasks,
    },
    NavItem {
        section: Section::Agents,
        label: "Agents",
        icon: Icon::People,
    },
];

/// Default groups shown on first run. Tools & Admin starts collapsed.
pub const GROUPS: &[NavGroup] = &[
    NavGroup {
        title: "OVERVIEW",
        collapsed_by_default: false,
        items: &[
            NavItem {
                section: Section::Dashboard,
                label: "Dashboard",
                icon: Icon::Dashboard,
            },
            NavItem {
                section: Section::Tasks,
                label: "Tasks",
                icon: Icon::Tasks,
            },
            NavItem {
                section: Section::Inbox,
                label: "Inbox",
                icon: Icon::Inbox,
            },
        ],
    },
    NavGroup {
        title: "CUSTOMERS & SALES",
        collapsed_by_default: false,
        items: &[
            NavItem {
                section: Section::Leads,
                label: "Leads",
                icon: Icon::People,
            },
            NavItem {
                section: Section::Clients,
                label: "Clients",
                icon: Icon::People,
            },
            NavItem {
                section: Section::Estimates,
                label: "Estimates & Proposals",
                icon: Icon::Doc,
            },
        ],
    },
    NavGroup {
        title: "JOBS & FIELD",
        collapsed_by_default: false,
        items: &[
            NavItem {
                section: Section::Jobs,
                label: "Jobs",
                icon: Icon::Jobs,
            },
            NavItem {
                section: Section::Schedule,
                label: "Schedule",
                icon: Icon::Calendar,
            },
            NavItem {
                section: Section::Subcontractors,
                label: "Subcontractors",
                icon: Icon::People,
            },
            NavItem {
                section: Section::Time,
                label: "Time & Equipment",
                icon: Icon::Tasks,
            },
        ],
    },
    NavGroup {
        title: "MONEY",
        collapsed_by_default: false,
        items: &[
            NavItem {
                section: Section::Billing,
                label: "Invoices & Billing",
                icon: Icon::Money,
            },
            NavItem {
                section: Section::JobCost,
                label: "Job Cost",
                icon: Icon::Money,
            },
            NavItem {
                section: Section::Purchasing,
                label: "Purchasing",
                icon: Icon::Money,
            },
        ],
    },
    NavGroup {
        title: "DOCUMENTS",
        collapsed_by_default: false,
        items: &[
            NavItem {
                section: Section::Documents,
                label: "Contracts & Docs",
                icon: Icon::Doc,
            },
            NavItem {
                section: Section::Templates,
                label: "Templates & Plans",
                icon: Icon::Doc,
            },
        ],
    },
];

/// Developer screens that must stay hidden at the top level on first run.
#[cfg(test)]
pub const DEV_SCREENS: &[&str] = &[
    "Server Connection",
    "Migrate",
    "Conflicts",
    "Agents",
    "Custom entities",
    "Formulas",
    "Audit",
    "Schema",
];

/// Labels visible in the default first-run sidebar, including the Tools toggle and Settings.
#[cfg(test)]
pub fn default_visible_labels() -> Vec<&'static str> {
    let mut labels = Vec::new();
    for group in GROUPS {
        for item in group.items {
            labels.push(item.label);
        }
    }
    labels.push("Tools & Admin");
    labels.push("Settings");
    labels
}

/// True when a section is highlighted for a consolidated parent row.
pub fn section_matches(current: Section, item: Section) -> bool {
    if current == item {
        return true;
    }
    match item {
        Section::Clients => matches!(current, Section::Sites),
        Section::Estimates => matches!(current, Section::Proposals),
        Section::Jobs => matches!(current, Section::Execution),
        Section::Time => matches!(current, Section::Equipment),
        Section::Documents => matches!(current, Section::Contracts),
        Section::Templates => matches!(current, Section::Plans),
        _ => false,
    }
}

/// Human title for the header.
pub fn screen_title(section: Section) -> &'static str {
    match section {
        Section::Dashboard => "Dashboard",
        Section::Leads => "Leads",
        Section::Clients | Section::Sites => "Clients",
        Section::Jobs | Section::Execution => "Jobs",
        Section::Estimates | Section::Proposals => "Estimates & Proposals",
        Section::Catalog => "Catalog",
        Section::Takeoff => "Takeoff",
        Section::Documents | Section::Contracts => "Contracts & Docs",
        Section::Templates | Section::Plans => "Templates & Plans",
        Section::Signatures => "Signatures",
        Section::Print => "Print",
        Section::Schedule => "Schedule",
        Section::Subcontractors => "Subcontractors",
        Section::Time | Section::Equipment => "Time & Equipment",
        Section::Purchasing => "Purchasing",
        Section::JobCost => "Job Cost",
        Section::Billing => "Invoices & Billing",
        Section::Customize => "Custom entities",
        Section::Records => "Records",
        Section::Workflows => "Workflows",
        Section::Automations => "Automations",
        Section::Forms => "Forms",
        Section::Views => "Views",
        Section::Formulas => "Formulas",
        Section::Designer => "Designer",
        Section::Plugins => "Plugins",
        Section::Packs => "Trade packs",
        Section::Workspace => "Workspace",
        Section::UsersRoles => "Users & Roles",
        Section::Audit => "Audit",
        Section::ServerConnection => "Server Connection",
        Section::Migrate => "Migrate",
        Section::Conflicts => "Conflicts",
        Section::Integrations => "Integrations",
        Section::Portals => "Portals",
        Section::Inbox => "Inbox",
        Section::Tasks => "Tasks",
        Section::Search => "Search",
        Section::Duplicates => "Duplicates",
        Section::Import => "Import",
        Section::Review => "Review Queue",
        Section::Settings => "Settings",
        Section::Agents => "Agents",
        Section::Backup => "Backup",
        Section::Security => "Security",
        Section::Updates => "Updates",
        Section::Licenses => "Licenses",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sidebar_has_at_most_eighteen_items() {
        let labels = default_visible_labels();
        assert!(labels.len() <= 18, "{labels:?} count {}", labels.len());
        for banned in DEV_SCREENS {
            assert!(
                !labels.iter().any(|label| label == banned),
                "{banned} visible by default"
            );
        }
        assert!(!labels.contains(&"Search"));
    }
}
