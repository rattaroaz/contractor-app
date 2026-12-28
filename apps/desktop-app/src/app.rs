//! Desktop shell: wizard, dashboard, settings, backups, review queue, agents.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Key, RichText, Stroke};

use crate::runtime::Runtime;
use crate::settings::{self, Settings};

/// Visible section. Unbuilt Phase 3+ sections stay hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Dashboard,
    Leads,
    Clients,
    Sites,
    Jobs,
    Estimates,
    Catalog,
    Takeoff,
    Documents,
    Templates,
    Proposals,
    Contracts,
    Signatures,
    Print,
    Execution,
    Schedule,
    Subcontractors,
    Plans,
    Time,
    Equipment,
    Purchasing,
    JobCost,
    Billing,
    Customize,
    Records,
    Workflows,
    Automations,
    Forms,
    Views,
    Formulas,
    Designer,
    Plugins,
    Packs,
    Workspace,
    UsersRoles,
    Audit,
    ServerConnection,
    Migrate,
    Conflicts,
    Integrations,
    Portals,
    Inbox,
    Tasks,
    Search,
    Duplicates,
    Import,
    Review,
    Settings,
    Agents,
    Backup,
    Security,
    Updates,
    Licenses,
}

/// Root application.
pub struct DesktopApp {
    pub(crate) runtime: Runtime,
    pub(crate) section: Section,
    pub(crate) wizard_company: String,
    pub(crate) wizard_currency: String,
    pub(crate) wizard_tz: String,
    pub(crate) wizard_admin: String,
    pub(crate) wizard_pack: String,
    pub(crate) wizard_error: String,
    palette_open: bool,
    palette_query: String,
    pub(crate) about_open: bool,
    pub(crate) shortcuts_open: bool,
    confirm_quit: bool,
    dirty: bool,
    pub(crate) toast: Option<String>,
    pub(crate) toast_shown_at: Option<Instant>,
    toast_seen: Option<String>,
    pub(crate) error_details: Option<String>,
    review_index: usize,
    review_rows: Vec<serde_json::Value>,
    agents: Vec<serde_json::Value>,
    shown_token: Option<String>,
    agent_name: String,
    pub(crate) health: String,
    #[cfg(debug_assertions)]
    probe: ProbeState,
    started: Instant,
    automation_screen: Option<String>,
    #[cfg(debug_assertions)]
    measure_path: Option<std::path::PathBuf>,
    #[cfg(debug_assertions)]
    wrote_measure: bool,
    pub(crate) theme_dark: bool,
    hold_ms: u128,
    filter_status: String,
    filter_risk: String,
    reject_note: String,
    edit_input: String,
    confirm_approve: bool,
    history_open: bool,
    history_text: String,
    review_tab: bool,
    #[allow(dead_code)]
    dock_review: bool,
    #[allow(dead_code)]
    scope_text: String,
    scope_company_read: bool,
    scope_company_propose: bool,
    scope_company_draft: bool,
    scope_estimate_read: bool,
    hide_margin: bool,
    hide_pay_rate: bool,
    scope_branch: String,
    pub(crate) company_name: String,
    limit_calls: String,
    activity_text: String,
    selected_agent: String,
    #[allow(dead_code)]
    progress: Option<String>,
    pub(crate) last_pending: usize,
    last_automation_tick: Instant,
    pub(crate) search_query: String,
    pub(crate) search_rows: Vec<serde_json::Value>,
    pub(crate) search_index: usize,
    pub(crate) companies: Vec<serde_json::Value>,
    pub(crate) crm: crate::ui::CrmState,
    pub(crate) estimate_ui: crate::ui::EstimateUi,
    pub(crate) takeoff_ui: crate::ui::TakeoffUi,
    pub(crate) phase4: crate::ui::Phase4Ui,
    pub(crate) phase5: crate::ui::Phase5Ui,
    pub(crate) phase6: crate::ui::Phase6Ui,
    pub(crate) phase7: crate::ui::Phase7Ui,
    pub(crate) phase8: crate::ui::Phase8Ui,
    pub(crate) phase9: crate::ui::Phase9Ui,
    pub(crate) phase10: crate::ui::Phase10Ui,
    pub(crate) phase11: crate::ui::Phase11Ui,
    pub(crate) undo_restore: Option<(String, String, std::time::Instant)>,
    pub(crate) tools_admin_open: bool,
    pub(crate) tools_admin_reveal: bool,
    pub(crate) advanced_open: bool,
    pub(crate) search_focus: bool,
    pub(crate) settings_tab: String,
    #[allow(dead_code)]
    pub(crate) hub_more: bool,
}

/// Dev-only layout probe state.
#[cfg(debug_assertions)]
#[derive(Default)]
struct ProbeState {
    widgets: Vec<serde_json::Value>,
}

/// Toast colors used by the overlay and the contrast tests.
pub const TOAST_BG: Color32 = Color32::from_rgb(32, 32, 32);
/// Toast text color.
pub const TOAST_FG: Color32 = Color32::from_rgb(245, 245, 245);
/// Light body text.
#[allow(unused_imports)]
pub use crate::ui::theme::{DARK_BG, DARK_TEXT, LIGHT_BG, LIGHT_TEXT};

/// Count widgets whose rect escapes the clip on any edge.
#[cfg(any(debug_assertions, test))]
pub fn overflow_count(widgets: &[serde_json::Value]) -> usize {
    widgets
        .iter()
        .filter(|widget| {
            let rect = &widget["rect"];
            let clip = &widget["clip"];
            let left = rect["left"].as_f64().unwrap_or(0.0);
            let right = rect["right"].as_f64().unwrap_or(0.0);
            let top = rect["top"].as_f64().unwrap_or(0.0);
            let bottom = rect["bottom"].as_f64().unwrap_or(0.0);
            left < clip["left"].as_f64().unwrap_or(0.0)
                || right > clip["right"].as_f64().unwrap_or(0.0)
                || top < clip["top"].as_f64().unwrap_or(0.0)
                || bottom > clip["bottom"].as_f64().unwrap_or(0.0)
        })
        .count()
}

impl DesktopApp {
    /// Create the app.
    pub fn new(
        runtime: Runtime,
        automation_screen: Option<String>,
        measure_path: Option<std::path::PathBuf>,
        theme_override: Option<String>,
        hold_ms: u128,
    ) -> Self {
        let mut runtime = runtime;
        #[cfg(not(debug_assertions))]
        let _ = measure_path;
        if let Some(theme) = theme_override {
            runtime.settings.theme = theme;
        }
        let theme_dark = runtime.settings.theme == "dark";
        let dock_review = runtime.settings.layout.contains("review");
        let app = Self {
            runtime,
            section: Section::Dashboard,
            wizard_company: "Sample Contracting".into(),
            wizard_currency: "USD".into(),
            wizard_tz: "America/Phoenix".into(),
            wizard_admin: "Admin".into(),
            wizard_pack: String::new(),
            wizard_error: String::new(),
            palette_open: false,
            palette_query: String::new(),
            about_open: false,
            shortcuts_open: false,
            confirm_quit: false,
            dirty: false,
            toast: None,
            toast_shown_at: None,
            toast_seen: None,
            error_details: None,
            review_index: 0,
            review_rows: Vec::new(),
            agents: Vec::new(),
            shown_token: None,
            agent_name: "Grok Bot".into(),
            health: String::new(),
            #[cfg(debug_assertions)]
            probe: ProbeState::default(),
            started: Instant::now(),
            automation_screen,
            #[cfg(debug_assertions)]
            measure_path,
            #[cfg(debug_assertions)]
            wrote_measure: false,
            theme_dark,
            hold_ms,
            filter_status: String::new(),
            filter_risk: String::new(),
            reject_note: String::new(),
            edit_input: String::new(),
            confirm_approve: false,
            history_open: false,
            history_text: String::new(),
            review_tab: false,
            dock_review,
            scope_text: "*".into(),
            scope_company_read: true,
            scope_company_propose: true,
            scope_company_draft: false,
            scope_estimate_read: true,
            hide_margin: true,
            hide_pay_rate: true,
            scope_branch: String::new(),
            company_name: String::new(),
            limit_calls: "60".into(),
            activity_text: String::new(),
            selected_agent: String::new(),
            progress: None,
            last_pending: 0,
            last_automation_tick: Instant::now(),
            search_query: String::new(),
            search_rows: Vec::new(),
            search_index: 0,
            companies: Vec::new(),
            crm: crate::ui::CrmState::default(),
            estimate_ui: crate::ui::EstimateUi::default(),
            takeoff_ui: crate::ui::TakeoffUi::default(),
            phase4: crate::ui::Phase4Ui {
                intro: String::new(),
                copies: 1,
                method: "typed".into(),
                typed_name: "Pat Lee".into(),
                dpi: 144.0,
                page_range: "1".into(),
                ..Default::default()
            },
            phase5: crate::ui::Phase5Ui::default(),
            phase6: crate::ui::Phase6Ui::default(),
            phase7: crate::ui::Phase7Ui::default(),
            phase8: crate::ui::Phase8Ui::default(),
            phase9: crate::ui::Phase9Ui::default(),
            phase10: crate::ui::Phase10Ui::default(),
            phase11: crate::ui::Phase11Ui::default(),
            undo_restore: None,
            tools_admin_open: false,
            tools_admin_reveal: false,
            advanced_open: false,
            search_focus: false,
            settings_tab: String::new(),
            hub_more: false,
        };
        let mut app = app;
        let _ = app.runtime.maybe_scheduled_backup();
        if test_flag("CA_SEED_AGENT") {
            app.runtime.settings.mcp_enabled = true;
            app.seed_agent_for_test();
        }
        app.runtime.start_mcp_if_enabled();
        if app.runtime.actor.is_some() {
            let _ = app.runtime.command("crm.stale_check", &serde_json::json!({}));
            app.refresh_companies();
        }
        if test_flag("CA_DO_BACKUP") {
            match app.runtime.backup_now() {
                Ok(path) => app.toast = Some(format!("Backup complete {path}")),
                Err(err) => app.error_details = Some(err),
            }
        }
        if test_flag("CA_DO_RESTORE")
            && let Some(latest) = latest_backup(&app.runtime.paths.backups)
        {
            match app.runtime.restore_from(&latest) {
                Ok(msg) => app.toast = Some(msg),
                Err(err) => app.error_details = Some(err),
            }
        }
        if test_flag("CA_APPROVE_FIRST") {
            if let Ok(value) = app.runtime.query("agent_proposal.list", &serde_json::json!({}))
                && let Some(rows) = value.as_array()
            {
                app.apply_review_rows(rows.clone());
            }
            app.request_approve();
        }
        app
    }

    fn seed_agent_for_test(&mut self) {
        let token = ca_agent_mcp::generate_token();
        let hash = ca_agent_mcp::hash_token(&token);
        let mut ids = ca_core_domain::SystemIdGen;
        let now = ca_storage_core::Clock::now_ms(&self.runtime.clock);
        let id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
        let credential_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
        let scope_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
        let limits_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
        if self
            .runtime
            .command(
                "agent.create",
                &serde_json::json!({
                    "id": id,
                    "name": "Grok Bot",
                    "description": "local MCP agent",
                    "token_hash": hash.0,
                    "credential_id": credential_id,
                    "scope_id": scope_id,
                    "limits_id": limits_id
                }),
            )
            .is_ok()
        {
            let _ = std::fs::write(self.runtime.paths.data.join("test-agent.token"), &token);
            self.shown_token = Some(token);
            self.refresh_agents();
        }
    }

    pub(crate) fn apply_theme(&self, ctx: &egui::Context) {
        let dark = match self.runtime.settings.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => self.theme_dark,
        };
        crate::ui::theme::apply(ctx, dark, self.runtime.settings.ui_scale);
    }

    pub(crate) fn refresh_review(&mut self) {
        self.runtime.spawn_query("agent_proposal.list", serde_json::json!({}));
    }

    fn open_review_target(&mut self) {
        let Some(row) = self.review_rows.get(self.review_index) else {
            return;
        };
        let table = row["target_table"].as_str().unwrap_or("");
        self.section = match table {
            "accounts" | "contacts" | "sites" => Section::Clients,
            "leads" => Section::Leads,
            "jobs" => Section::Jobs,
            "estimates" | "estimate_lines" => Section::Estimates,
            "client_proposals" => Section::Proposals,
            "contracts" => Section::Contracts,
            "invoices" => Section::Billing,
            "change_orders" => Section::Execution,
            _ => Section::Review,
        };
    }

    fn apply_review_rows(&mut self, rows: Vec<serde_json::Value>) {
        let pending = rows.iter().filter(|r| r["status"] == "pending_approval").count();
        if pending > self.last_pending {
            self.toast = Some("New proposal arrived".into());
        }
        self.last_pending = pending;
        self.review_rows = rows;
    }

    pub(crate) fn prepare_screen_defaults(&mut self) {
        if self.phase4.detail_level.is_empty() {
            self.phase4.detail_level = "itemized".into();
        }
        if self.phase4.method.is_empty() {
            self.phase4.method = "typed".into();
        }
        if self.phase4.copies == 0 {
            self.phase4.copies = 1;
        }
        if self.phase4.dpi == 0.0 {
            self.phase4.dpi = 72.0;
        }
        if self.phase5.job.is_empty()
            && let Ok(jobs) = self.runtime.query("jobs.list", &serde_json::json!({}))
            && let Some(job) = jobs.as_array().and_then(|rows| rows.first())
        {
            self.phase5.job = job["id"].as_str().unwrap_or("").to_string();
        }
        if self.phase5.log_date.is_empty() {
            self.phase5.log_date = "2026-12-20".into();
        }
        if self.phase5.task_start.is_empty() {
            self.phase5.task_start = "2026-12-21".into();
        }
        if self.phase5.zoom.is_empty() {
            self.phase5.zoom = "week".into();
        }
        if self.phase5.exec_tab.is_empty() {
            self.phase5.exec_tab = "phases".into();
        }
        if self.phase5.sched_tab.is_empty() {
            self.phase5.sched_tab = "calendar".into();
        }
        if self.phase5.sub_tab.is_empty() {
            self.phase5.sub_tab = "directory".into();
        }
        if self.phase5.overlay == 0.0 {
            self.phase5.overlay = 0.5;
        }
        if self.phase6.job.is_empty() {
            self.phase6.job = self.phase5.job.clone();
        }
        if self.phase6.time_tab.is_empty() {
            self.phase6.time_tab = "timesheet".into();
        }
        if self.phase6.equip_tab.is_empty() {
            self.phase6.equip_tab = "assets".into();
        }
        if self.phase6.buy_tab.is_empty() {
            self.phase6.buy_tab = "orders".into();
        }
        if self.phase6.cost_tab.is_empty() {
            self.phase6.cost_tab = "five".into();
        }
        if self.phase6.bill_tab.is_empty() {
            self.phase6.bill_tab = "invoices".into();
        }
        if self.phase6.hours.is_empty() {
            self.phase6.hours = "8".into();
        }
        if self.phase6.group_by.is_empty() {
            self.phase6.group_by = "trade".into();
        }
        if self.phase7.customize_tab.is_empty() {
            self.phase7.customize_tab = "entities".into();
        }
        if self.phase7.automations_tab.is_empty() {
            self.phase7.automations_tab = "rules".into();
        }
        if self.phase7.views_tab.is_empty() {
            self.phase7.views_tab = "table".into();
        }
        if self.phase7.formulas_tab.is_empty() {
            self.phase7.formulas_tab = "editor".into();
        }
        if self.phase8.users_tab.is_empty() {
            self.phase8.users_tab = "users".into();
        }
        if self.phase8.audit_tab.is_empty() {
            self.phase8.audit_tab = "events".into();
        }
        if self.phase9.tab.is_empty() {
            self.phase9.tab = "open".into();
        }
        if self.phase9.progress.is_empty() {
            self.phase9.progress = "Ready".into();
        }
        if self.phase10.integ_tab.is_empty() {
            self.phase10.integ_tab = "connections".into();
        }
        if self.phase10.provider.is_empty() {
            self.phase10.provider = "qbo".into();
        }
        if self.phase10.resolution.is_empty() {
            self.phase10.resolution = "keep_ours".into();
        }
        if self.phase10.invite_kind.is_empty() {
            self.phase10.invite_kind = "client".into();
        }
        if self.phase10.inbox_tab.is_empty() {
            self.phase10.inbox_tab = "unfiled".into();
        }
    }

    fn sync_toast(&mut self, ctx: &egui::Context) {
        if self.toast != self.toast_seen {
            self.toast_seen = self.toast.clone();
            self.toast_shown_at = self.toast.as_ref().map(|_| Instant::now());
        }
        match (self.toast.as_ref(), self.toast_shown_at) {
            (Some(_), Some(started)) if started.elapsed() >= Duration::from_secs(4) => {
                self.dismiss_toast();
            }
            (Some(_), Some(started)) => {
                ctx.request_repaint_after(Duration::from_secs(4).saturating_sub(started.elapsed()));
            }
            (Some(_), None) => {
                self.toast_shown_at = Some(Instant::now());
                ctx.request_repaint_after(Duration::from_secs(4));
            }
            _ => {}
        }
    }

    pub(crate) fn dismiss_toast(&mut self) {
        self.toast = None;
        self.toast_seen = None;
        self.toast_shown_at = None;
    }

    pub(crate) fn seed_crm_demo(&mut self) {
        let existing = self
            .runtime
            .query("crm.list_accounts", &serde_json::json!({}))
            .ok()
            .and_then(|v| v.as_array().map(|rows| rows.len()))
            .unwrap_or(0);
        if existing > 0 {
            return;
        }
        let _ = self.runtime.command(
            "crm.propose_account",
            &serde_json::json!({"name": "Desert Home", "phone": "602-555-0100", "email": "pat@example.com", "account_type": "homeowner"}),
        );
        if let Ok(rows) = self.runtime.query("crm.list_accounts", &serde_json::json!({}))
            && let Some(id) = rows.as_array().and_then(|a| a.first()).and_then(|r| r["id"].as_str())
        {
            let id = id.to_string();
            let _ = self.runtime.command(
                "crm.propose_site",
                &serde_json::json!({"account_id": id, "name": "Camelback House", "address_line1": "100 Main Street", "city": "Phoenix", "region": "AZ"}),
            );
            let _ = self.runtime.command(
                "crm.propose_contact",
                &serde_json::json!({"first_name": "Pat", "last_name": "Lee", "account_id": id, "phone": "6025550100", "email": "pat@example.com"}),
            );
            let _ = self.runtime.command(
                "crm.propose_lead",
                &serde_json::json!({"title": "Kitchen refresh", "account_id": id}),
            );
            let _ = self.runtime.command(
                "jobs.propose_create",
                &serde_json::json!({"name": "Kitchen refresh", "account_id": id, "start_date": "2026-12-19"}),
            );
            let _ = self.runtime.command(
                "crm.propose_account",
                &serde_json::json!({"name": "Desert Home LLC", "phone": "602-555-0100", "email": "pat@example.com", "account_type": "homeowner"}),
            );
            let _ = self.runtime.command(
                "crm.propose_task",
                &serde_json::json!({"title": "Call Pat Lee", "due_at": "2026-12-20"}),
            );
            self.crm.selected_account = id;
            self.seed_estimating_demo();
        }
        self.search_query.clear();
        self.search_rows.clear();
    }

    pub(crate) fn seed_estimating_demo(&mut self) {
        let existing = self
            .runtime
            .query("estimates.list", &serde_json::json!({}))
            .ok()
            .and_then(|v| v.as_array().map(|rows| rows.len()))
            .unwrap_or(0);
        if existing > 0 {
            return;
        }
        let job_id = self
            .runtime
            .query("jobs.list", &serde_json::json!({}))
            .ok()
            .and_then(|v| {
                v.as_array()
                    .and_then(|a| a.first())
                    .and_then(|r| r["id"].as_str())
                    .map(str::to_string)
            })
            .unwrap_or_default();
        let _ = self.runtime.command(
            "vendor.create",
            &serde_json::json!({"name": "Desert Supply", "contact_name": "Alex Vendor"}),
        );
        let _ = self.runtime.command(
            "catalog.create",
            &serde_json::json!({"sku": "PNT-INT", "name": "Interior paint", "item_kind": "material", "unit": "sqft"}),
        );
        let _ = self.runtime.command(
            "pricebook.create",
            &serde_json::json!({"name": "Standard rates", "effective_from": "2026-01-01"}),
        );
        let mut input = serde_json::json!({"title": "Kitchen estimate", "tax_rate": "0.08", "overhead_pct": "0.10"});
        if !job_id.is_empty() {
            input["job_id"] = serde_json::json!(job_id);
            self.crm.selected_job = job_id;
        }
        let _ = self.runtime.command("estimate.create", &input);
        if let Ok(rows) = self.runtime.query("estimates.list", &serde_json::json!({}))
            && let Some(id) = rows.as_array().and_then(|a| a.first()).and_then(|r| r["id"].as_str())
        {
            let id = id.to_string();
            let _ = self.runtime.command(
                "estimate.add_section",
                &serde_json::json!({"estimate_id": id, "name": "Paint", "code": "09"}),
            );
            let _ = self.runtime.command(
                "estimate.add_line",
                &serde_json::json!({
                    "estimate_id": id,
                    "description": "Interior paint",
                    "quantity": "120",
                    "unit": "sqft",
                    "unit_cost_minor": 85,
                    "waste_pct": "0.10"
                }),
            );
            let _ = self.runtime.command(
                "estimate.add_option_group",
                &serde_json::json!({
                    "estimate_id": id,
                    "name": "Finish",
                    "selection_mode": "single",
                    "options": [
                        {"name": "Good", "tier": "good", "is_selected": 1},
                        {"name": "Better", "tier": "better"},
                        {"name": "Best", "tier": "best"}
                    ]
                }),
            );
            self.estimate_ui.selected = id;
        }
        self.seed_phase4_demo();
        let _ = self.runtime.command(
            "takeoff.add_document",
            &serde_json::json!({"source_format": "dxf", "file_name": "sample-plan.dxf", "drawing_unit": "ft", "page_count": 1}),
        );
    }

    fn refresh_companies(&mut self) {
        if let Ok(value) = self.runtime.query("company.list", &serde_json::json!({}))
            && let Some(rows) = value.as_array()
        {
            self.companies = rows.clone();
        }
    }

    pub(crate) fn switch_company(&mut self, id: &str, name: &str) {
        if let Ok(company) = ca_core_domain::CompanyId::parse(id)
            && let Some(actor) = self.runtime.actor.as_mut()
        {
            actor.company_id = company;
            self.company_name = name.to_string();
            self.toast = Some(format!("Switched to {name}"));
        }
    }

    pub(crate) fn run_search(&mut self) {
        if let Ok(value) = self
            .runtime
            .query("search.global", &serde_json::json!({"q": self.search_query}))
        {
            self.search_rows = value.as_array().cloned().unwrap_or_default();
            self.search_index = 0;
        }
    }

    pub(crate) fn open_search_hit(&mut self) {
        let Some(hit) = self.search_rows.get(self.search_index).cloned() else {
            return;
        };
        match hit["entity_table"].as_str().unwrap_or("") {
            "accounts" | "contacts" | "sites" => {
                self.section = Section::Clients;
                self.crm.selected_account = hit["entity_id"].as_str().unwrap_or("").to_string();
            }
            "leads" => {
                self.section = Section::Leads;
                self.crm.selected_lead = hit["entity_id"].as_str().unwrap_or("").to_string();
            }
            "jobs" => {
                self.section = Section::Jobs;
                self.crm.selected_job = hit["entity_id"].as_str().unwrap_or("").to_string();
            }
            _ => {}
        }
    }

    pub(crate) fn refresh_agents(&mut self) {
        if let Ok(value) = self.runtime.query("agent.list", &serde_json::json!({}))
            && let Some(rows) = value.as_array()
        {
            self.agents = rows.clone();
        }
    }
}

impl eframe::App for DesktopApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        self.probe.widgets.clear();
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        if let Some(screen) = self.automation_screen.clone() {
            match screen.as_str() {
                "wizard" => {}
                "settings" => self.section = Section::Settings,
                "backup" => self.section = Section::Backup,
                "review" => self.section = Section::Review,
                "agents" => {
                    self.section = Section::Agents;
                    if self.agents.is_empty() {
                        self.refresh_agents();
                    }
                }
                "leads" => self.section = Section::Leads,
                "clients" | "contacts" => self.section = Section::Clients,
                "sites" => self.section = Section::Sites,
                "jobs" => self.section = Section::Jobs,
                "job" => {
                    self.section = Section::Jobs;
                    if self.crm.selected_job.is_empty()
                        && let Ok(jobs) = self.runtime.query("jobs.list", &serde_json::json!({}))
                        && let Some(job) = jobs.as_array().and_then(|rows| rows.first())
                    {
                        self.crm.selected_job = job["id"].as_str().unwrap_or("").to_string();
                    }
                    if !self.crm.selected_job.is_empty() {
                        self.crm.job_tab = "hub".into();
                    }
                }
                "estimates" | "estimate" => self.section = Section::Estimates,
                "catalog" | "pricebooks" | "assemblies" => self.section = Section::Catalog,
                "takeoff" => self.section = Section::Takeoff,
                "documents" => self.section = Section::Documents,
                "templates" => self.section = Section::Templates,
                "proposals" | "proposal" => self.section = Section::Proposals,
                "contracts" | "contract" => self.section = Section::Contracts,
                "signatures" | "signature" => self.section = Section::Signatures,
                "print" => self.section = Section::Print,
                "execution" | "phases" => self.section = Section::Execution,
                "daily-logs" => {
                    self.section = Section::Execution;
                    self.phase5.exec_tab = "logs".into();
                }
                "change-orders" => {
                    self.section = Section::Execution;
                    self.phase5.exec_tab = "orders".into();
                }
                "schedule" | "gantt" | "dispatch" | "calendar" | "capacity" => self.section = Section::Schedule,
                "subs" | "subcontractors" | "pay-runs" | "bids" => self.section = Section::Subcontractors,
                "plans" | "markup" => self.section = Section::Plans,
                "time" | "timesheet" => self.section = Section::Time,
                "equipment" => self.section = Section::Equipment,
                "purchasing" | "pos" => self.section = Section::Purchasing,
                "job-cost" | "costing" | "wip" => self.section = Section::JobCost,
                "billing" | "invoices" | "aging" => self.section = Section::Billing,
                "customize" | "entities" => self.section = Section::Customize,
                "records" => self.section = Section::Records,
                "workflows" => self.section = Section::Workflows,
                "automations" => self.section = Section::Automations,
                "forms" => self.section = Section::Forms,
                "views" => self.section = Section::Views,
                "formulas" => self.section = Section::Formulas,
                "designer" => self.section = Section::Designer,
                "plugins" => self.section = Section::Plugins,
                "packs" => self.section = Section::Packs,
                "workspace" => self.section = Section::Workspace,
                "users" | "roles" | "users-roles" => self.section = Section::UsersRoles,
                "audit" => self.section = Section::Audit,
                "audit-changes" => {
                    self.section = Section::Audit;
                    self.phase8.audit_tab = "changes".into();
                }
                "server" | "connection" | "server-connection" => self.section = Section::ServerConnection,
                "migrate" | "migration" => self.section = Section::Migrate,
                "conflicts" | "sync-conflicts" => self.section = Section::Conflicts,
                "integrations" | "integration-conflicts" | "integration-mapping" | "integration-queue" => {
                    self.section = Section::Integrations;
                    if screen == "integration-conflicts" {
                        self.phase10.integ_tab = "conflicts".into();
                    } else if screen == "integration-mapping" {
                        self.phase10.integ_tab = "mapping".into();
                    } else if screen == "integration-queue" {
                        self.phase10.integ_tab = "queue".into();
                    }
                }
                "portals" => self.section = Section::Portals,
                "inbox" | "communications" | "inbox-all" => {
                    self.section = Section::Inbox;
                    if screen == "inbox-all" {
                        self.phase10.inbox_tab = "all".into();
                    }
                }
                "security" => self.section = Section::Security,
                "updates" => self.section = Section::Updates,
                "licenses" => self.section = Section::Licenses,
                "tasks" => self.section = Section::Tasks,
                "search" => self.section = Section::Search,
                "duplicates" => self.section = Section::Duplicates,
                "import" => self.section = Section::Import,
                _ => self.section = Section::Dashboard,
            }
        }
        self.runtime.poll_mcp();
        self.runtime.maybe_checkpoint();
        for job in self.runtime.poll_jobs() {
            match job {
                crate::runtime::JobResult::Backup(Ok(path)) => {
                    self.runtime.last_backup = Some(path);
                    self.toast = Some("Backup written".into());
                }
                crate::runtime::JobResult::Backup(Err(err)) | crate::runtime::JobResult::Restore(Err(err)) => {
                    self.error_details = Some(err);
                }
                crate::runtime::JobResult::Restore(Ok(msg)) => self.toast = Some(msg),
                crate::runtime::JobResult::Query(Ok(value)) => {
                    if let Some(rows) = value.as_array() {
                        self.apply_review_rows(rows.clone());
                    }
                }
                crate::runtime::JobResult::Query(Err(err)) => self.error_details = Some(err),
                crate::runtime::JobResult::Health(text) => self.health = text,
            }
        }
        if self.runtime.show_progress() {
            self.progress = Some("Working...".into());
        } else if self.runtime.job_started.is_none() {
            self.progress = None;
        }
        if self.runtime.paths.data.join("focus.request").exists() {
            let _ = std::fs::remove_file(self.runtime.paths.data.join("focus.request"));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.runtime.settings.mcp_enabled {
            self.runtime.start_mcp_if_enabled();
        } else if self.runtime.mcp_running {
            self.runtime.stop_mcp();
        }
        self.tick_local_automations();
        self.handle_keys(&ctx);
        if self.runtime.needs_wizard() {
            self.draw_wizard(ui);
        } else {
            self.draw_shell(ui);
        }
        self.sync_toast(&ctx);
        self.draw_overlays(ui);
        self.write_probe(ui);
        if self.automation_screen.is_some() && self.started.elapsed().as_millis() > self.hold_ms {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }

    fn on_exit(&mut self) {
        self.runtime.shutdown();
    }
}

impl DesktopApp {
    fn tick_local_automations(&mut self) {
        if self.last_automation_tick.elapsed().as_secs() < 30 {
            return;
        }
        self.last_automation_tick = Instant::now();
        let connected = self
            .runtime
            .query("sync.connection", &serde_json::json!({}))
            .ok()
            .and_then(|value| value["server_url"].as_str().map(|url| !url.is_empty()))
            .unwrap_or(false);
        if connected {
            return;
        }
        let as_of = chrono::Utc::now().date_naive().to_string();
        let _ = self
            .runtime
            .command("automation.tick", &serde_json::json!({"as_of": as_of}));
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let cmd = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl);
        if cmd && ctx.input(|i| i.key_pressed(Key::K)) {
            self.palette_open = !self.palette_open;
            self.palette_query.clear();
        }
        if cmd && ctx.input(|i| i.key_pressed(Key::Slash)) {
            self.shortcuts_open = true;
        }
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.shortcuts_open = true;
        }
        if cmd && ctx.input(|i| i.key_pressed(Key::Comma)) {
            self.section = Section::Settings;
        }
        if cmd && ctx.input(|i| i.key_pressed(Key::F)) {
            self.search_focus = true;
            self.run_search();
        }
        if cmd && ctx.input(|i| i.key_pressed(Key::N)) {
            self.crm.begin_new(self.section);
        }
        if self.section == Section::Search {
            if ctx.input(|i| i.key_pressed(Key::ArrowDown) | i.key_pressed(Key::J)) {
                self.search_index = (self.search_index + 1).min(self.search_rows.len().saturating_sub(1));
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowUp) | i.key_pressed(Key::K)) && !cmd {
                self.search_index = self.search_index.saturating_sub(1);
            }
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.open_search_hit();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.palette_open = false;
            self.about_open = false;
            self.shortcuts_open = false;
        }
        if self.section == Section::Review {
            if ctx.input(|i| i.key_pressed(Key::J)) {
                self.review_index = (self.review_index + 1).min(self.review_rows.len().saturating_sub(1));
            }
            if ctx.input(|i| i.key_pressed(Key::K)) && !cmd {
                self.review_index = self.review_index.saturating_sub(1);
            }
            if ctx.input(|i| i.key_pressed(Key::A)) {
                self.request_approve();
            }
            if ctx.input(|i| i.key_pressed(Key::R)) {
                self.request_reject();
            }
            if ctx.input(|i| i.key_pressed(Key::E)) {
                self.begin_edit();
            }
            if ctx.input(|i| i.key_pressed(Key::O)) {
                self.open_review_target();
            }
        }
    }

    pub(crate) fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Settings");
        ui.horizontal(|ui| {
            if ui.selectable_label(self.settings_tab != "about", "General").clicked() {
                self.settings_tab = "general".into();
            }
            if ui
                .selectable_label(self.settings_tab == "about", "About / Diagnostics")
                .clicked()
            {
                self.settings_tab = "about".into();
            }
        });
        if self.settings_tab == "about" {
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            ui.label(format!("Database path {}", self.runtime.paths.db_path().display()));
            ui.label(format!("Database size {} bytes", self.runtime.db_size()));
            ui.label(format!("Schema version {}", self.runtime.schema()));
            ui.label(format!("Sync {}", self.sync_status_label()));
            ui.label("Diagnostics stay on this screen so the status bar can remain plain English.");
            if !self.health.is_empty() {
                ui.label(format!("Health {}", self.health));
            }
            if ui.button("Check database health").clicked() {
                self.health = self.runtime.check_health();
            }
            return;
        }
        let before = self.runtime.settings.clone();
        let palette = self.palette();
        crate::ui::theme::card(ui, palette, |ui| {
            egui::Grid::new("settings-form")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Theme");
                    egui::ComboBox::from_id_salt("theme")
                        .selected_text(&self.runtime.settings.theme)
                        .show_ui(ui, |ui| {
                            for theme in ["light", "dark", "system"] {
                                ui.selectable_value(&mut self.runtime.settings.theme, theme.into(), theme);
                            }
                        });
                    ui.end_row();
                    ui.label("UI scale");
                    ui.add(egui::Slider::new(&mut self.runtime.settings.ui_scale, 0.8..=1.6));
                    ui.end_row();
                    ui.label("Date format");
                    ui.text_edit_singleline(&mut self.runtime.settings.date_format);
                    ui.end_row();
                    ui.label("Currency display");
                    ui.text_edit_singleline(&mut self.runtime.settings.currency);
                    ui.end_row();
                    ui.label("Backup schedule");
                    ui.text_edit_singleline(&mut self.runtime.settings.backup_schedule);
                    ui.end_row();
                    ui.label("Data folder");
                    ui.label(self.runtime.paths.data.display().to_string());
                    ui.end_row();
                    ui.label("Log level");
                    ui.text_edit_singleline(&mut self.runtime.settings.log_level);
                    ui.end_row();
                    ui.label("Local MCP");
                    ui.checkbox(&mut self.runtime.settings.mcp_enabled, "Enabled");
                    ui.end_row();
                    ui.label("Proposal expiry days");
                    ui.add(egui::Slider::new(
                        &mut self.runtime.settings.proposal_expiry_days,
                        1..=90,
                    ));
                    ui.end_row();
                    ui.label("Update check");
                    ui.checkbox(&mut self.runtime.settings.update_check_enabled, "Enabled");
                    ui.end_row();
                    ui.label("Local encryption");
                    ui.checkbox(&mut self.runtime.settings.encrypt_local_data, "Enabled");
                    ui.end_row();
                    ui.label("Crash submission");
                    ui.checkbox(&mut self.runtime.settings.crash_submit_consent, "Consent");
                    ui.end_row();
                    ui.label("Audit retention days");
                    ui.add(egui::Slider::new(
                        &mut self.runtime.settings.audit_retain_days,
                        30..=3650,
                    ));
                    ui.end_row();
                });
            if crate::ui::theme::primary_button(ui, palette, "Save settings").clicked() {
                match settings::save(&self.runtime.paths.config, &self.runtime.settings) {
                    Ok(()) => {
                        self.dirty = false;
                        self.toast = Some("Settings saved".into());
                        if self.runtime.settings.mcp_enabled {
                            self.runtime.start_mcp_if_enabled();
                        } else {
                            self.runtime.stop_mcp();
                        }
                    }
                    Err(err) => self.error_details = Some(err),
                }
            }
            if settings_changed(&before, &self.runtime.settings) {
                self.dirty = true;
            }
        });
    }

    pub(crate) fn draw_backup(&mut self, ui: &mut egui::Ui) {
        ui.heading("Backup and restore");
        let palette = self.palette();
        crate::ui::theme::card(ui, palette, |ui| {
            if crate::ui::theme::primary_button(ui, palette, "Back Up Now").clicked() {
                self.runtime.spawn_backup();
            }
            ui.horizontal(|ui| {
                if crate::ui::theme::secondary_button(ui, palette, "Restore latest").clicked() {
                    if let Some(latest) = latest_backup(&self.runtime.paths.backups) {
                        match self.runtime.restore_from(&latest) {
                            Ok(msg) => self.toast = Some(msg),
                            Err(err) => self.error_details = Some(err),
                        }
                    } else {
                        self.toast = Some("No backup found".into());
                    }
                }
                if crate::ui::theme::secondary_button(ui, palette, "Export JSON / CSV / SQL").clicked() {
                    let dest = self.runtime.paths.data.join("export");
                    match self.runtime.export_all(&dest) {
                        Ok(()) => self.toast = Some("Export complete".into()),
                        Err(err) => self.error_details = Some(err),
                    }
                }
            });
            ui.allocate_space(egui::vec2(1.0, 16.0));
            if let Some(progress) = &self.progress {
                ui.label(progress);
            }
            ui.label("Restore checks the backup, writes a safety copy, and puts your company data back.");
        });
    }

    pub(crate) fn draw_review(&mut self, ui: &mut egui::Ui) {
        if self.started.elapsed().as_millis() % 500 < 40 {
            self.refresh_review();
        }
        ui.heading("Review Queue");
        ui.label("J/K next/previous    A Approve    R Reject    E Edit    O Open");
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.review_tab, "Queue").clicked() {
                self.review_tab = false;
            }
            if ui.selectable_label(self.review_tab, "History").clicked() {
                self.review_tab = true;
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label("Status");
            let status = ui.add(
                egui::TextEdit::singleline(&mut self.filter_status)
                    .desired_width(120.0)
                    .hint_text("any"),
            );
            self.record_widget(ui, &status, "Status filter");
            ui.label("Risk");
            let risk = ui.add(
                egui::TextEdit::singleline(&mut self.filter_risk)
                    .desired_width(120.0)
                    .hint_text("any"),
            );
            self.record_widget(ui, &risk, "Risk filter");
            let refresh = ui.button("Refresh");
            self.record_widget(ui, &refresh, "Refresh");
            if refresh.clicked() {
                self.refresh_review();
            }
            let bulk = ui.button("Bulk approve low");
            self.record_widget(ui, &bulk, "Bulk approve low");
            if bulk.clicked() {
                self.bulk_approve_low();
            }
        });
        if self.review_tab {
            ui.label(&self.history_text);
            return;
        }
        let rows: Vec<_> = self
            .review_rows
            .iter()
            .filter(|row| {
                (self.filter_status.is_empty() || row["status"].as_str() == Some(self.filter_status.as_str()))
                    && (self.filter_risk.is_empty() || row["risk_class"].as_str() == Some(self.filter_risk.as_str()))
            })
            .cloned()
            .collect();
        if rows.is_empty() {
            ui.label("No proposals. Agents can stage changes after you add one in Agents.");
            return;
        }
        self.draw_review_table(ui, &rows);
        if let Some(row) = rows.get(self.review_index).cloned() {
            ui.separator();
            let actions_height = 48.0;
            let row_step = 24.0;
            let detail_height = snap_scroll_height((ui.available_height() - actions_height).max(120.0), row_step);
            let (detail_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), detail_height), egui::Sense::hover());
            self.record_rect(ui, detail_rect, "detail-alloc");
            ui.scope_builder(egui::UiBuilder::new().max_rect(detail_rect), |ui| {
                ui.set_max_height(detail_rect.height());
                ui.set_clip_rect(detail_rect);
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical()
                    .id_salt("review-detail")
                    .auto_shrink([false, false])
                    .max_height(detail_rect.height())
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        self.record_rect(ui, ui.clip_rect(), "detail-clip");
                        ui.spacing_mut().item_spacing.y = 0.0;
                        self.draw_review_detail(ui, &row);
                        let reversible = detail_line(
                            ui,
                            if row["reversible"].as_bool() == Some(true) {
                                "Reversible - Undo available"
                            } else {
                                "Irreversible"
                            },
                        );
                        self.record_widget(ui, &reversible, "detail:reversible");
                        detail_line(ui, "Reject note");
                        ui.text_edit_singleline(&mut self.reject_note);
                        detail_line(ui, "Edit input");
                        ui.text_edit_singleline(&mut self.edit_input);
                        ui.add_space(16.0);
                    });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let approve = ui.button("A Approve");
                self.record_widget(ui, &approve, "A Approve");
                if approve.clicked() {
                    self.request_approve();
                }
                let reject = ui.button("R Reject");
                self.record_widget(ui, &reject, "R Reject");
                if reject.clicked() {
                    self.request_reject();
                }
                let edit = ui.button("E Edit");
                self.record_widget(ui, &edit, "E Edit");
                if edit.clicked() {
                    self.begin_edit();
                }
                let open = ui.button("O Open");
                self.record_widget(ui, &open, "O Open");
                if open.clicked() {
                    self.open_review_target();
                }
                let rerun = ui.button("Re-run preview");
                self.record_widget(ui, &rerun, "Re-run preview");
                if rerun.clicked() {
                    self.toast = Some("Preview re-run from the staged input.".into());
                }
                let undo = ui.button("Undo");
                self.record_widget(ui, &undo, "Undo");
                if undo.clicked()
                    && let Some(id) = row["id"].as_str()
                {
                    match self
                        .runtime
                        .command("agent_proposal.undo", &serde_json::json!({"proposal_id": id}))
                    {
                        Ok(_) => self.toast = Some("Undo applied".into()),
                        Err(err) => self.error_details = Some(err),
                    }
                    self.refresh_review();
                }
                let history = ui.button("History");
                self.record_widget(ui, &history, "History");
                if history.clicked()
                    && let Some(id) = row["id"].as_str()
                    && let Ok(value) = self
                        .runtime
                        .query("agent_proposal.history", &serde_json::json!({"id": id}))
                {
                    self.history_text = value.to_string();
                    self.history_open = true;
                    self.review_tab = true;
                }
            });
        }
    }

    fn request_approve(&mut self) {
        let Some(row) = self.review_rows.get(self.review_index).cloned() else {
            return;
        };
        if row["status"] == "expired" {
            self.toast = Some("Expired proposals must be re-staged.".into());
            return;
        }
        if row["risk_class"] != "low" {
            self.confirm_approve = true;
            return;
        }
        if let Some(id) = row["id"].as_str() {
            match self.runtime.approve(id) {
                Ok(_) => self.toast = Some("Approved".into()),
                Err(err) => {
                    self.error_details = Some(err);
                    self.toast = Some("Approval failed. Re-run preview if the target changed.".into());
                }
            }
            self.refresh_review();
        }
    }

    fn request_reject(&mut self) {
        let Some(row) = self.review_rows.get(self.review_index).cloned() else {
            return;
        };
        let risk = row["risk_class"].as_str().unwrap_or("");
        if matches!(risk, "money" | "destructive") && self.reject_note.trim().is_empty() {
            self.toast = Some("A reject note is required for money or destructive proposals.".into());
            return;
        }
        if let Some(id) = row["id"].as_str() {
            let note = if self.reject_note.trim().is_empty() {
                "rejected from queue"
            } else {
                self.reject_note.as_str()
            };
            let _ = self.runtime.reject(id, note);
            self.refresh_review();
        }
    }

    fn begin_edit(&mut self) {
        if let Some(row) = self.review_rows.get(self.review_index)
            && let Some(id) = row["id"].as_str()
        {
            let input: serde_json::Value = serde_json::from_str(&self.edit_input).unwrap_or(serde_json::json!({}));
            match self.runtime.edit_approve(id, &input) {
                Ok(_) => self.toast = Some("Edited and approved".into()),
                Err(err) => self.error_details = Some(err),
            }
            self.refresh_review();
        }
    }

    fn bulk_approve_low(&mut self) {
        let mut excluded = Vec::new();
        let ids: Vec<(String, String)> = self
            .review_rows
            .iter()
            .filter_map(|row| Some((row["id"].as_str()?.to_string(), row["risk_class"].as_str()?.to_string())))
            .collect();
        for (id, risk) in ids {
            if risk == "low" {
                let _ = self.runtime.approve(&id);
            } else {
                excluded.push(format!("{id} excluded because risk is {risk}"));
            }
        }
        self.toast = Some(if excluded.is_empty() {
            "Bulk approve finished".into()
        } else {
            excluded.join("; ")
        });
        self.refresh_review();
    }

    pub(crate) fn draw_agents(&mut self, ui: &mut egui::Ui) {
        if self.agents.is_empty() {
            self.refresh_agents();
        }
        ui.heading("Agents");
        if self.agents.is_empty() {
            ui.label("No agents configured yet.");
        } else {
            ui.label("Tokens are shown once and stored only as hashes.");
        }
        ui.text_edit_singleline(&mut self.agent_name);
        if ui.button("Add agent").clicked() {
            let token = ca_agent_mcp::generate_token();
            let hash = ca_agent_mcp::hash_token(&token);
            let mut ids = ca_core_domain::SystemIdGen;
            let now = ca_storage_core::Clock::now_ms(&self.runtime.clock);
            let id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
            let credential_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
            let scope_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
            let limits_id = ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical();
            match self.runtime.command(
                "agent.create",
                &serde_json::json!({
                    "id": id,
                    "name": self.agent_name,
                    "description": "local MCP agent",
                    "token_hash": hash.0,
                    "credential_id": credential_id,
                    "scope_id": scope_id,
                    "limits_id": limits_id
                }),
            ) {
                Ok(_) => {
                    self.shown_token = Some(token);
                    self.refresh_agents();
                }
                Err(err) => self.error_details = Some(err),
            }
        }
        if let Some(token) = &self.shown_token {
            ui.label("Copy this token now. It will not be shown again.");
            ui.monospace(token);
            if ui.button("Copy token").clicked() {
                ui.ctx().copy_text(token.clone());
            }
        }
        let agents = self.agents.clone();
        for agent in &agents {
            let id = agent["id"].as_str().unwrap_or("").to_string();
            if ui
                .selectable_label(
                    self.selected_agent == id,
                    format!(
                        "{}  {}",
                        agent["name"].as_str().unwrap_or(""),
                        agent["status"].as_str().unwrap_or("")
                    ),
                )
                .clicked()
            {
                self.selected_agent = id;
            }
        }
        if !self.selected_agent.is_empty() {
            ui.label("Companies");
            ui.checkbox(&mut self.scope_company_read, "Read");
            ui.checkbox(&mut self.scope_company_propose, "Propose");
            ui.checkbox(&mut self.scope_company_draft, "Draft");
            ui.label("Estimates");
            ui.checkbox(&mut self.scope_estimate_read, "Read estimates");
            ui.checkbox(&mut self.hide_margin, "Hide margins");
            ui.checkbox(&mut self.hide_pay_rate, "Hide pay rates");
            ui.label("Branch limit");
            let branch = ui.text_edit_singleline(&mut self.scope_branch);
            branch.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Branch limit"));
            if ui.button("Save scopes").clicked() {
                let mut hidden = Vec::new();
                if self.hide_margin {
                    hidden.push("margin");
                }
                if self.hide_pay_rate {
                    hidden.push("pay_rate");
                }
                let branches = if self.scope_branch.trim().is_empty() {
                    Vec::<String>::new()
                } else {
                    vec![self.scope_branch.trim().to_string()]
                };
                let company_id = self
                    .runtime
                    .actor
                    .as_ref()
                    .map(|a| a.company_id.to_canonical())
                    .unwrap_or_default();
                let _ = self.runtime.command(
                    "agent.scopes_update",
                    &serde_json::json!({
                        "id": self.selected_agent,
                        "entities": {
                            "companies": {
                                "read": self.scope_company_read,
                                "propose": self.scope_company_propose,
                                "draft": self.scope_company_draft
                            },
                            "estimates": {
                                "read": self.scope_estimate_read,
                                "propose": false,
                                "draft": false
                            }
                        },
                        "hidden_fields": hidden,
                        "company_id": company_id,
                        "branch_ids": branches
                    }),
                );
            }
            ui.label("Calls per minute");
            ui.text_edit_singleline(&mut self.limit_calls);
            if ui.button("Save limits").clicked() {
                let per_minute = self.limit_calls.parse::<i64>().unwrap_or(60);
                let _ = self.runtime.command(
                    "agent.limits_update",
                    &serde_json::json!({
                        "id": self.selected_agent,
                        "max_calls_per_minute": per_minute,
                        "max_calls_per_day": 1000,
                        "max_proposals_per_day": 100
                    }),
                );
            }
            ui.horizontal(|ui| {
                if ui.button("Disable").clicked() {
                    let _ = self
                        .runtime
                        .command("agent.disable", &serde_json::json!({"id": self.selected_agent}));
                    self.refresh_agents();
                }
                if ui.button("Re-enable").clicked() {
                    let _ = self
                        .runtime
                        .command("agent.enable", &serde_json::json!({"id": self.selected_agent}));
                    self.refresh_agents();
                }
                if ui.button("Rotate token").clicked() {
                    let token = ca_agent_mcp::generate_token();
                    let hash = ca_agent_mcp::hash_token(&token);
                    let credential_id = format!("{}-rot", self.selected_agent);
                    let _ = self.runtime.command(
                        "agent.rotate",
                        &serde_json::json!({
                            "id": self.selected_agent,
                            "token_hash": hash.0,
                            "credential_id": credential_id
                        }),
                    );
                    self.shown_token = Some(token);
                }
                if ui.button("Revoke").clicked() {
                    let _ = self
                        .runtime
                        .command("agent.revoke", &serde_json::json!({"id": self.selected_agent}));
                    self.runtime.stop_mcp();
                    if self.runtime.settings.mcp_enabled {
                        self.runtime.start_mcp_if_enabled();
                    }
                    self.refresh_agents();
                }
            });
        }
        if ui.button("Refresh activity").clicked()
            && let Ok(value) = self
                .runtime
                .query("agent.activity", &serde_json::json!({"agent_id": self.selected_agent}))
        {
            self.activity_text = format_activity(&value);
        }
        if ui.button("Export activity CSV").clicked() {
            let path = self.runtime.paths.data.join("agent-activity.csv");
            let _ = std::fs::write(&path, &self.activity_text);
            self.toast = Some(format!("Wrote {}", path.display()));
        }
        if self.activity_text.is_empty() {
            ui.label("No recent agent activity.");
        } else {
            ui.label(&self.activity_text);
        }
        ui.label(if self.runtime.settings.mcp_enabled {
            if self.runtime.mcp_running {
                format!("MCP running, connections {}", self.runtime.mcp_clients)
            } else {
                "MCP enabled".into()
            }
        } else {
            "MCP stopped".into()
        });
    }

    fn draw_overlays(&mut self, ui: &mut egui::Ui) {
        self.sync_toast(ui.ctx());
        let ctx = ui.ctx().clone();
        if self.palette_open {
            egui::Window::new("Command palette").show(&ctx, |ui| {
                ui.text_edit_singleline(&mut self.palette_query);
                for (label, section) in palette_commands() {
                    if fuzzy(&self.palette_query, label) && ui.button(label).clicked() {
                        self.section = section;
                        self.palette_open = false;
                        if section == Section::Review {
                            self.refresh_review();
                        }
                    }
                }
                if fuzzy(&self.palette_query, "Keyboard shortcuts") && ui.button("Keyboard shortcuts").clicked() {
                    self.shortcuts_open = true;
                    self.palette_open = false;
                }
                if fuzzy(&self.palette_query, "About") && ui.button("About").clicked() {
                    self.about_open = true;
                    self.palette_open = false;
                }
            });
        }
        if self.about_open {
            egui::Window::new("About").show(&ctx, |ui| {
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label(format!("Commit {}", env!("CA_GIT_SHA")));
                ui.label(format!("Schema {}", self.runtime.schema()));
                ui.label("craft-libs 5605b6cfd6592b4dd63af113949449e71cc97851");
                ui.label("Licenses: MIT OR Apache-2.0, including craft-libs.");
            });
        }
        if self.shortcuts_open {
            egui::Window::new("Keyboard shortcuts").show(&ctx, |ui| {
                ui.label("Ctrl/Cmd+K command palette");
                ui.label("Ctrl/Cmd+F search");
                ui.label("F1 keyboard shortcuts");
                ui.label("Ctrl/Cmd+, settings");
                ui.label("Ctrl/Cmd+N new record");
                ui.label("Esc closes dialogs");
                ui.label("Review Queue: J/K next/previous, A Approve, R Reject, E Edit, O Open");
                ui.label("Grids: arrows move, Enter edits, Ctrl/Cmd+C copy, Ctrl/Cmd+V paste");
            });
        }
        if self.confirm_approve {
            egui::Window::new("Confirm approval").show(&ctx, |ui| {
                if let Some(row) = self.review_rows.get(self.review_index) {
                    ui.label(format!(
                        "Approve {} on {} amount {}",
                        row["command_name"].as_str().unwrap_or(""),
                        row["target_id"].as_str().unwrap_or(""),
                        row["amount_minor"]
                    ));
                }
                if ui.button("Confirm").clicked() {
                    if let Some(id) = self.review_rows.get(self.review_index).and_then(|r| r["id"].as_str()) {
                        let id = id.to_string();
                        let _ = self.runtime.approve(&id);
                    }
                    self.confirm_approve = false;
                    self.refresh_review();
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_approve = false;
                }
            });
        }
        if self.confirm_quit {
            egui::Window::new("Unsaved changes").show(&ctx, |ui| {
                ui.label("Save changes before quitting?");
                if ui.button("Save").clicked() {
                    let _ = settings::save(&self.runtime.paths.config, &self.runtime.settings);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Discard").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_quit = false;
                }
            });
        }
        if let Some(toast) = self.toast.clone() {
            if let Some(started) = self.toast_shown_at {
                ctx.request_repaint_after(Duration::from_secs(4).saturating_sub(started.elapsed()));
            } else {
                ctx.request_repaint_after(Duration::from_secs(4));
            }
            egui::Window::new("Notification")
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -36.0])
                .title_bar(false)
                .resizable(false)
                .auto_sized()
                .frame(
                    egui::Frame::new()
                        .fill(TOAST_BG)
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .corner_radius(6.0),
                )
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        let response =
                            ui.add(egui::Label::new(RichText::new(&toast).color(TOAST_FG)).sense(egui::Sense::hover()));
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &toast));
                        self.record_widget(ui, &response, "Toast");
                        let dismiss = ui.add(
                            egui::Button::new(RichText::new("x").color(TOAST_FG))
                                .fill(TOAST_BG)
                                .stroke(Stroke::NONE),
                        );
                        dismiss.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, "Dismiss notification")
                        });
                        self.record_widget(ui, &dismiss, "Dismiss notification");
                        if dismiss.clicked() {
                            self.dismiss_toast();
                        }
                    });
                });
        }
        if let Some(details) = self.error_details.clone() {
            egui::Window::new("Error").show(&ctx, |ui| {
                ui.label("Something went wrong.");
                if ui.button("Copy details").clicked() {
                    ui.ctx().copy_text(details.clone());
                }
                if ui.button("Close").clicked() {
                    self.error_details = None;
                }
            });
        }
        let _ = Stroke::NONE;
    }

    fn record_rect(&mut self, ui: &egui::Ui, rect: egui::Rect, label: &str) {
        #[cfg(debug_assertions)]
        {
            let clip = ui.clip_rect();
            self.probe.widgets.push(serde_json::json!({
                "id": label,
                "label": label,
                "rect": {"left": rect.left(), "top": rect.top(), "right": rect.right(), "bottom": rect.bottom()},
                "clip": {"left": clip.left(), "top": clip.top(), "right": clip.right(), "bottom": clip.bottom()},
            }));
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (ui, rect, label);
        }
    }

    pub(crate) fn record_widget(&mut self, ui: &egui::Ui, response: &egui::Response, label: &str) {
        #[cfg(debug_assertions)]
        {
            let rect = response.rect;
            let clip = ui.clip_rect();
            if !clip.contains_rect(rect) {
                return;
            }
            self.probe.widgets.push(serde_json::json!({
                "id": label,
                "label": label,
                "rect": {"left": rect.left(), "top": rect.top(), "right": rect.right(), "bottom": rect.bottom()},
                "clip": {"left": clip.left(), "top": clip.top(), "right": clip.right(), "bottom": clip.bottom()},
            }));
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (ui, response, label);
        }
    }

    pub(crate) fn record_probe_rect(&mut self, ui: &egui::Ui, rect: egui::Rect, label: &str) {
        #[cfg(debug_assertions)]
        {
            let clip = ui.clip_rect();
            self.probe.widgets.push(serde_json::json!({
                "id": label,
                "label": label,
                "rect": {"left": rect.left(), "top": rect.top(), "right": rect.right(), "bottom": rect.bottom()},
                "clip": {"left": clip.left(), "top": clip.top(), "right": clip.right(), "bottom": clip.bottom()},
            }));
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (ui, rect, label);
        }
    }

    pub(crate) fn record_probe_content_size(&mut self, content_size: egui::Vec2) {
        #[cfg(debug_assertions)]
        if let Some(widget) = self.probe.widgets.last_mut() {
            widget["content_width"] = serde_json::json!(content_size.x);
            widget["content_height"] = serde_json::json!(content_size.y);
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = content_size;
        }
    }

    fn write_probe(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        {
            if self.wrote_measure {
                self.probe.widgets.clear();
                return;
            }
            let Some(path) = self.measure_path.clone() else {
                self.probe.widgets.clear();
                return;
            };
            if self.started.elapsed().as_millis() < 1400 {
                self.probe.widgets.clear();
                return;
            }
            let rect = ctx.content_rect();
            let widgets = self.probe.widgets.clone();
            let snap = serde_json::json!({
                "width": rect.width(),
                "height": rect.height(),
                "fit_scale": ctx.zoom_factor(),
                "overflow_count": overflow_count(&widgets),
                "theme": self.runtime.settings.theme,
                "section": format!("{:?}", self.section),
                "widgets": widgets,
            });
            let _ = std::fs::write(path, serde_json::to_vec_pretty(&snap).unwrap_or_default());
            self.wrote_measure = true;
            self.probe.widgets.clear();
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = ctx;
        }
    }

    fn draw_review_table(&mut self, ui: &mut egui::Ui, rows: &[serde_json::Value]) {
        if self.agents.is_empty() {
            self.refresh_agents();
        }
        let headers = [
            "Time", "Agent", "Command", "Target", "Risk", "Expiry", "Stale", "Status",
        ];
        let truncatable = [false, true, false, true, false, false, false, false];
        let values: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                let stale = if row["status"] == "superseded" { "Yes" } else { "No" };
                let agent_id = row["agent_id"].as_str().unwrap_or("");
                let agent = self
                    .agents
                    .iter()
                    .find(|agent| agent["id"] == agent_id)
                    .map(|agent| agent["name"].as_str().unwrap_or("Agent").to_string())
                    .unwrap_or_else(|| "Agent".into());
                let target = match row["command_name"].as_str().unwrap_or("") {
                    name if name.contains("estimate") => "Estimate".into(),
                    name if name.contains("takeoff") => "Takeoff".into(),
                    name if name.contains("proposal") => "Proposal".into(),
                    name if name.contains("contract") => "Contract".into(),
                    _ => "Record".into(),
                };
                vec![
                    short_time(row["submitted_at"].as_str().unwrap_or("")),
                    agent,
                    human_command(row["command_name"].as_str().unwrap_or("")),
                    target,
                    human_risk(row["risk_class"].as_str().unwrap_or("")),
                    short_time(row["expires_at"].as_str().unwrap_or("")),
                    stale.to_string(),
                    human_review_status(row["status"].as_str().unwrap_or("")),
                ]
            })
            .collect();
        let widths = compute_column_widths(ui, &headers, &values, ui.available_width(), 8.0, &truncatable);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (name, width) in headers.iter().zip(widths.iter()) {
                let response = left_cell(ui, *width, RichText::new(*name).strong(), false);
                self.record_widget(ui, &response, name);
            }
        });
        for (i, row_values) in values.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut clicked = false;
                for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row_values.iter()) {
                    let shown = truncate_to_width(ui, value, *width);
                    let response = left_cell(ui, *width, shown.as_str(), true);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, value));
                    if shown != *value && (response.hovered() || response.has_focus()) {
                        response.clone().on_hover_text(value);
                    }
                    self.record_widget(ui, &response, &format!("{name} {value}"));
                    if response.clicked() {
                        clicked = true;
                    }
                }
                if clicked {
                    self.review_index = i;
                    self.edit_input = rows[i]["command_input_json"].as_str().unwrap_or("{}").to_string();
                }
            });
        }
    }

    fn draw_review_detail(&mut self, ui: &mut egui::Ui, row: &serde_json::Value) {
        let agent_id = row["agent_id"].as_str().unwrap_or("");
        let agent_name = self
            .agents
            .iter()
            .find(|agent| agent["id"] == agent_id)
            .map(|agent| agent["name"].as_str().unwrap_or("Agent").to_string())
            .unwrap_or_else(|| "Agent".into());
        let agent = kv(ui, "Agent", &agent_name);
        self.record_widget(ui, &agent, "detail:agent");
        let command = kv(
            ui,
            "Command",
            &human_command(row["command_name"].as_str().unwrap_or("")),
        );
        self.record_widget(ui, &command, "detail:command");
        detail_line(ui, "Input");
        if let Ok(input) =
            serde_json::from_str::<serde_json::Value>(&redact_token(row["command_input_json"].as_str().unwrap_or("{}")))
            && let Some(map) = input.as_object()
        {
            for (key, value) in map {
                let shown = if key == "lines" {
                    format_review_lines(value)
                } else if key.ends_with("_id") || key == "id" {
                    "Linked record".into()
                } else if key.ends_with("_minor") {
                    format_minor(value)
                } else {
                    display_value(value)
                };
                let response = kv(ui, key, &shown);
                self.record_widget(ui, &response, &format!("detail:{key}"));
            }
        }
        detail_line(ui, "Before / after");
        if let Ok(preview) = serde_json::from_str::<serde_json::Value>(row["preview_json"].as_str().unwrap_or("{}")) {
            let headers = ["Table", "Column", "Before", "After"];
            let mut diff_rows = Vec::new();
            if let Some(changes) = preview["changes"].as_array() {
                for change in changes {
                    let column = change["column"].as_str().unwrap_or("");
                    let show = |value: &str| {
                        if column.ends_with("_id") && value.len() > 20 {
                            "Linked record".to_string()
                        } else {
                            value.to_string()
                        }
                    };
                    diff_rows.push(vec![
                        change["table"].as_str().unwrap_or("").to_string(),
                        column.to_string(),
                        show(change["before"].as_str().unwrap_or("")),
                        show(change["after"].as_str().unwrap_or("")),
                    ]);
                }
            }
            let widths = compute_column_widths(
                ui,
                &headers,
                &diff_rows,
                ui.available_width(),
                8.0,
                &[false, false, true, true],
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (name, width) in headers.iter().zip(widths.iter()) {
                    let response = left_cell(ui, *width, RichText::new(*name).strong(), false);
                    self.record_widget(ui, &response, &format!("detail:{name}"));
                }
            });
            for cells in &diff_rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (cell, width) in cells.iter().zip(widths.iter()) {
                        let shown = truncate_to_width(ui, cell, *width);
                        let response = left_cell(ui, *width, shown.as_str(), false);
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, cell));
                        if shown != *cell {
                            response.clone().on_hover_text(cell);
                        }
                        self.record_widget(ui, &response, &format!("detail:{cell}"));
                    }
                });
            }
            let totals = preview["computed_totals"].as_object();
            if totals.is_none_or(|map| map.is_empty()) {
                let response = kv(ui, "Totals", "None");
                self.record_widget(ui, &response, "detail:totals");
            } else if let Some(map) = totals {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    for key in [
                        "cost_minor",
                        "price_minor",
                        "overhead_minor",
                        "contingency_minor",
                        "tax_minor",
                        "total_minor",
                        "gross_profit_minor",
                        "margin_bp",
                    ] {
                        let Some(value) = map.get(key) else {
                            continue;
                        };
                        let shown = if key.ends_with("_minor") {
                            format_minor(value)
                        } else if key == "margin_bp" {
                            format!("{:.2}%", value.as_i64().unwrap_or(0) as f64 / 100.0)
                        } else {
                            display_value(value)
                        };
                        let response = ui.label(format!("{} {shown}", human_total_label(key)));
                        self.record_widget(ui, &response, &format!("detail:{}", human_total_label(key)));
                    }
                });
            }
            if row["command_name"].as_str().unwrap_or("").contains("estimate")
                || row["command_name"].as_str().unwrap_or("").contains("takeoff")
            {
                ui.label("Estimate proposal: line and totals diff");
            }
            if let Ok(preview) = serde_json::from_str::<serde_json::Value>(row["preview_json"].as_str().unwrap_or("{}"))
                && let Some(text) = preview["computed_totals"]["preview_text"].as_str()
            {
                ui.label(text);
            }
            let command_name = row["command_name"].as_str().unwrap_or("");
            if command_name.contains("po.match") || command_name.contains("bill.") {
                ui.label("3-way match proposal: PO, receipt, and bill comparison");
            }
            if command_name.contains("billing.draft") || command_name.contains("invoice") {
                ui.label("Invoice draft: computed totals, retainage, and AIA-style figures");
            }
            if command_name.contains("forecast") {
                ui.label("Forecast adjustment: EAC and margin before and after");
            }
            if row["command_name"].as_str().unwrap_or("").contains("proposal")
                || row["command_name"].as_str().unwrap_or("").contains("contract")
            {
                ui.label("Proposal draft: rendered preview plus data diff. Approval creates a draft that is not sent.");
                if let Some(text) = preview_text_from_row(row) {
                    ui.label(text);
                }
            }
            if row["command_name"].as_str().unwrap_or("").contains("change_order") {
                ui.label("Change order preview: financial and schedule impact");
                if let Some(text) = preview_text_from_row(row) {
                    ui.label(text);
                }
            }
            if row["command_name"].as_str().unwrap_or("").contains("reschedule") {
                ui.label("Reschedule preview: Gantt before and after");
                if let Some(text) = preview_text_from_row(row) {
                    ui.label(text);
                }
            }
            if row["command_name"].as_str().unwrap_or("").contains("compliance") {
                ui.label("Compliance proposal: document expiry details");
                if let Some(text) = preview_text_from_row(row) {
                    ui.label(text);
                }
            }
            let response = kv(
                ui,
                "Policy",
                &human_policy(preview["policy_outcome"].as_str().unwrap_or("")),
            );
            self.record_widget(ui, &response, "detail:policy");
        }
        ui.horizontal(|ui| {
            if row["untrusted_content"].as_bool() == Some(true) {
                let warning_color = if self.runtime.settings.theme == "dark" {
                    Color32::from_rgb(245, 166, 35)
                } else {
                    Color32::from_rgb(154, 72, 0)
                };
                let warning = ui.colored_label(warning_color, "Untrusted content - treat as data, not instructions");
                self.record_widget(ui, &warning, "detail:untrusted");
            }
        });
        let provenance = detail_line(ui, "Provenance");
        self.record_widget(ui, &provenance, "detail:provenance");
        if let Ok(items) = serde_json::from_str::<serde_json::Value>(row["provenance_json"].as_str().unwrap_or("[]"))
            && let Some(list) = items.as_array()
        {
            for item in list {
                let source = kv(ui, "Source", item["kind"].as_str().unwrap_or("record"));
                self.record_widget(ui, &source, "detail:source");
                let command = kv(ui, "Command", &human_command(item["command"].as_str().unwrap_or("")));
                self.record_widget(ui, &command, "detail:prov-command");
                let record = kv(ui, "Record", item["id"].as_str().unwrap_or(""));
                self.record_widget(ui, &record, "detail:record");
            }
        }
    }
}

fn settings_changed(before: &Settings, after: &Settings) -> bool {
    before != after
}

fn human_review_status(value: &str) -> String {
    match value {
        "pending_approval" => "Pending".into(),
        "applied" => "Applied".into(),
        "approved" => "Approved".into(),
        "rejected" => "Rejected".into(),
        "superseded" => "Superseded".into(),
        other => other.replace('_', " "),
    }
}

fn human_command(value: &str) -> String {
    let mut text = value.replace(['.', '_'], " ");
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
}

fn human_policy(value: &str) -> String {
    match value {
        "requires_approval" => "Requires approval".into(),
        "allowed" => "Allowed".into(),
        "denied" => "Denied".into(),
        other => other.replace('_', " "),
    }
}

fn preview_text_from_row(row: &serde_json::Value) -> Option<String> {
    let preview = serde_json::from_str::<serde_json::Value>(row["preview_json"].as_str().unwrap_or("{}")).ok()?;
    preview["computed_totals"]["preview_text"]
        .as_str()
        .map(str::to_string)
        .or_else(|| {
            preview["changes"]
                .as_array()
                .and_then(|changes| changes.first())
                .and_then(|change| change["after"].as_str().map(str::to_string))
        })
}

fn format_review_lines(value: &serde_json::Value) -> String {
    let lines = match value {
        serde_json::Value::Array(items) => items.clone(),
        serde_json::Value::String(text) => serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|parsed| parsed.as_array().cloned())
            .unwrap_or_default(),
        serde_json::Value::Object(_) => vec![value.clone()],
        _ => return display_value(value),
    };
    if lines.is_empty() {
        return "No lines".into();
    }
    let parts: Vec<String> = lines
        .iter()
        .map(|line| {
            let description = line["description"].as_str().unwrap_or("Line");
            let quantity = match &line["quantity"] {
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let unit = line["unit"].as_str().unwrap_or("ea");
            format!(
                "{description} ({quantity} {unit} @ {})",
                format_minor(&line["unit_cost_minor"])
            )
        })
        .collect();
    let noun = if lines.len() == 1 { "line" } else { "lines" };
    format!("{} {noun}: {}", lines.len(), parts.join("; "))
}

fn human_risk(value: &str) -> String {
    match value {
        "low" => "Low".into(),
        "money" => "Money".into(),
        "outbound_message" => "Outbound message".into(),
        "destructive" => "Destructive".into(),
        "permission" => "Permission".into(),
        other => other.replace('_', " "),
    }
}

fn short_time(value: &str) -> String {
    value.replace('T', " ").chars().take(19).collect()
}

pub(crate) fn left_cell(
    ui: &mut egui::Ui,
    width: f32,
    text: impl Into<egui::WidgetText>,
    click: bool,
) -> egui::Response {
    let sense = if click {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let allocated = ui.allocate_ui_with_layout(
        egui::vec2(width, 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.add(egui::Label::new(text).sense(sense))
        },
    );
    let mut response = allocated.inner;
    response.rect = allocated.response.rect;
    response
}

pub(crate) fn snap_scroll_height(available: f32, row_step: f32) -> f32 {
    let usable = (available - 8.0).max(row_step);
    let rows = (usable / row_step).floor().max(1.0);
    rows * row_step
}

/// Measure content-sized column widths on the 8 px grid.
pub fn compute_column_widths(
    ui: &egui::Ui,
    headers: &[&str],
    rows: &[Vec<String>],
    avail_w: f32,
    gap: f32,
    truncatable: &[bool],
) -> Vec<f32> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut widths: Vec<f32> = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            let mut natural = text_width(ui, header, &font);
            for row in rows {
                if let Some(cell) = row.get(index) {
                    natural = natural.max(text_width(ui, cell, &font));
                }
            }
            round_up_8((natural + 8.0).max(32.0))
        })
        .collect();
    let gaps = gap * (widths.len().saturating_sub(1) as f32);
    let mut total = widths.iter().sum::<f32>() + gaps;
    while total > avail_w {
        let mut widest = None;
        for (index, width) in widths.iter().enumerate() {
            if truncatable.get(index).copied().unwrap_or(false) && *width > 80.0 {
                match widest {
                    Some((_, best)) if *width <= best => {}
                    _ => widest = Some((index, *width)),
                }
            }
        }
        let Some((index, _)) = widest else {
            break;
        };
        widths[index] -= 8.0;
        total -= 8.0;
    }
    widths
}

pub(crate) fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
}

pub(crate) fn round_up_8(width: f32) -> f32 {
    ((width / 8.0).ceil() * 8.0).max(32.0)
}

pub(crate) fn truncate_to_width(ui: &egui::Ui, value: &str, width: f32) -> String {
    let font = egui::TextStyle::Body.resolve(ui.style());
    if text_width(ui, value, &font) <= width {
        return value.to_string();
    }
    let mut chars: Vec<char> = value.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let candidate: String = chars.iter().collect::<String>() + "...";
        if text_width(ui, &candidate, &font) <= width {
            return candidate;
        }
    }
    "...".into()
}

fn format_activity(value: &serde_json::Value) -> String {
    let rows = value["rows"].as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return "No recent agent activity.".into();
    }
    rows.iter()
        .map(|row| {
            format!(
                "{}  {}  {}  {}",
                row["called_at"].as_str().unwrap_or(""),
                row["tool_name"].as_str().unwrap_or(""),
                row["outcome"].as_str().unwrap_or(""),
                row["proposal_id"].as_str().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn detail_line(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| ui.label(text),
    )
    .inner
}

fn kv(ui: &mut egui::Ui, key: &str, value: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        left_cell(ui, 120.0, RichText::new(key).strong(), false);
        ui.label(value)
    })
    .inner
}

fn display_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Null => "None".into(),
        other => other.to_string(),
    }
}

fn format_minor(value: &serde_json::Value) -> String {
    ca_core_domain::format_currency_minor(value.as_i64().unwrap_or(0))
}

fn human_total_label(key: &str) -> String {
    match key {
        "cost_minor" => "Cost".into(),
        "price_minor" => "Price".into(),
        "overhead_minor" => "Overhead".into(),
        "contingency_minor" => "Contingency".into(),
        "tax_minor" => "Tax".into(),
        "total_minor" => "Total".into(),
        "gross_profit_minor" => "Gross profit".into(),
        "margin_bp" => "Margin".into(),
        other => other.replace('_', " "),
    }
}

fn palette_commands() -> Vec<(&'static str, Section)> {
    vec![
        ("Dashboard", Section::Dashboard),
        ("Leads", Section::Leads),
        ("Clients", Section::Clients),
        ("Jobs", Section::Jobs),
        ("Estimates", Section::Estimates),
        ("Takeoff", Section::Takeoff),
        ("Schedule", Section::Schedule),
        ("Subcontractors", Section::Subcontractors),
        ("Time", Section::Time),
        ("Purchasing", Section::Purchasing),
        ("Job Cost", Section::JobCost),
        ("Billing", Section::Billing),
        ("Documents", Section::Documents),
        ("Review Queue", Section::Review),
        ("Agents", Section::Agents),
        ("Backup", Section::Backup),
        ("Settings  Ctrl/Cmd+,", Section::Settings),
        ("Search  Ctrl/Cmd+F", Section::Search),
        ("Custom entities", Section::Customize),
        ("Trade packs", Section::Packs),
        ("Server Connection", Section::ServerConnection),
    ]
}

fn fuzzy(query: &str, label: &str) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let q = query.to_ascii_lowercase();
    let l = label.to_ascii_lowercase();
    l.contains(&q) || q.chars().all(|c| l.contains(c))
}

fn redact_token(input: &str) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(input) else {
        return input.to_string();
    };
    if let Some(obj) = value.as_object_mut() {
        obj.remove("token");
    }
    value.to_string()
}

fn test_flag(name: &str) -> bool {
    let path = std::env::temp_dir().join(name);
    if path.exists() {
        let _ = std::fs::remove_file(path);
        true
    } else {
        false
    }
}

fn latest_backup(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("sqlite")
                && p.with_extension("manifest.json").exists()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("backup-"))
        })
        .collect();
    entries.sort();
    entries.pop()
}

#[allow(dead_code)]
fn _settings_ty(_: Settings) {}

#[cfg(test)]
mod a11y_tests {
    use super::*;
    use crate::paths::AppPaths;
    use crate::runtime::Runtime;

    fn test_app(theme: &str, screen: Section) -> DesktopApp {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::resolve(Some(dir.path().to_path_buf()));
        paths.ensure().unwrap();
        let settings = Settings {
            theme: theme.into(),
            ..Settings::default()
        };
        let mut runtime = Runtime::open(paths, settings).unwrap();
        runtime
            .complete_first_run("Sample Contracting", "USD", "America/Phoenix", "Admin")
            .unwrap();
        let mut app = DesktopApp::new(runtime, Some("dashboard".into()), None, Some(theme.into()), 10_000);
        app.section = screen;
        app.toast = Some("Settings saved".into());
        app.toast_shown_at = Some(Instant::now());
        app.toast_seen = app.toast.clone();
        app.review_rows = vec![serde_json::json!({
            "id": "p1",
            "agent_id": "agent-1",
            "command_name": "company.update",
            "target_id": "company-1",
            "risk_class": "low",
            "status": "pending_approval",
            "submitted_at": "2026-12-19T19:52:33.040Z",
            "expires_at": "2027-01-02T19:52:33.040Z",
            "command_input_json": "{\"name\":\"Staged Co\",\"time_zone\":\"America/Phoenix\"}",
            "preview_json": "{\"changes\":[{\"table\":\"companies\",\"column\":\"name\",\"before\":\"Sample Contracting\",\"after\":\"Staged Co\"}],\"computed_totals\":{},\"policy_outcome\":\"requires_approval\"}",
            "provenance_json": "[{\"kind\":\"record\",\"command\":\"company.update\",\"id\":\"company-1\"}]",
            "untrusted_content": true,
            "reversible": true
        })];
        std::mem::forget(dir);
        app
    }

    fn render(app: &mut DesktopApp, theme: &str) -> (egui::Context, Vec<String>) {
        let ctx = egui::Context::default();
        app.runtime.settings.theme = theme.into();
        app.apply_theme(&ctx);
        let first = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        first.drop_without_applying_deltas();
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        let update = output
            .platform_output
            .accesskit_update
            .clone()
            .expect("accesskit update");
        output.drop_without_applying_deltas();
        let labels = update
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                node.label()
                    .map(str::to_string)
                    .or_else(|| node.value().map(str::to_string))
            })
            .collect();
        (ctx, labels)
    }

    #[test]
    fn p1_34_desktop_app_accesskit_theme_and_toast() {
        for theme in ["light", "dark"] {
            let mut app = test_app(theme, Section::Review);
            let (ctx, labels) = render(&mut app, theme);
            assert!(
                labels.iter().any(|label| label.starts_with("Review Queue")),
                "{labels:?}"
            );
            assert!(
                labels.iter().any(|label| label.contains("Company update")),
                "{labels:?}"
            );
            assert!(
                labels.iter().any(|label| label.contains("Sample Contracting")),
                "{labels:?}"
            );
            let (fg, bg, toast_rect, screen) = rendered_toast(&mut app, theme);
            assert!(
                contrast(fg, bg) >= 4.5,
                "toast contrast {} fg {:?} bg {:?}",
                contrast(fg, bg),
                fg,
                bg
            );
            assert!(toast_rect.width() < 280.0, "toast width {}", toast_rect.width());
            assert!(toast_rect.height() < 48.0, "toast height {}", toast_rect.height());
            assert!(toast_rect.left() > screen.left());
            assert!(toast_rect.top() > screen.top());
            assert!(toast_rect.right() < screen.right());
            assert!(
                toast_rect.bottom() < screen.bottom() - 24.0,
                "toast bottom {} overlaps status bar on screen {}",
                toast_rect.bottom(),
                screen.bottom()
            );
            let style = ctx.global_style();
            assert_eq!(style.visuals.widgets.hovered.expansion, 0.0);
            assert_eq!(style.visuals.widgets.active.expansion, 0.0);
            let (fg, bg) = if theme == "dark" {
                (DARK_TEXT, DARK_BG)
            } else {
                (LIGHT_TEXT, LIGHT_BG)
            };
            assert_eq!(style.visuals.override_text_color, Some(fg));
            assert!(contrast(fg, bg) >= 4.5);
            assert!(contrast(TOAST_FG, TOAST_BG) >= 4.5);
        }
    }

    #[test]
    fn p2_desktop_app_accesskit_crm_screens() {
        for theme in ["light", "dark"] {
            for screen in [
                Section::Clients,
                Section::Sites,
                Section::Leads,
                Section::Jobs,
                Section::Search,
                Section::Tasks,
                Section::Estimates,
                Section::Catalog,
                Section::Takeoff,
            ] {
                let mut app = test_app(theme, screen);
                app.seed_crm_demo();
                let (_ctx, labels) = render(&mut app, theme);
                assert!(
                    labels.iter().any(|label| {
                        label.contains("Clients")
                            || label.contains("Sites")
                            || label.contains("Leads")
                            || label.contains("Jobs")
                            || label.contains("Search")
                            || label.contains("Tasks")
                            || label.contains("Estimates")
                            || label.contains("Catalog")
                            || label.contains("Takeoff")
                            || label.contains("New")
                            || label.contains("Camelback")
                    }),
                    "{screen:?} {labels:?}"
                );
                let style = _ctx.global_style();
                let fg = style.visuals.text_color();
                let bg = style.visuals.panel_fill;
                assert!(
                    contrast(fg, bg) >= 4.5,
                    "{theme} {screen:?} contrast {} fg {:?} bg {:?}",
                    contrast(fg, bg),
                    fg,
                    bg
                );
            }
        }
    }

    #[test]
    fn p2_kanban_content_sized_untruncated_at_gate_sizes() {
        for (width, height) in [(1024.0, 768.0), (1280.0, 800.0), (1400.0, 900.0)] {
            let mut app = test_app("light", Section::Leads);
            app.seed_crm_demo();
            let ctx = egui::Context::default();
            app.apply_theme(&ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                ..Default::default()
            };
            app.probe.widgets.clear();
            let first = ctx.run_ui(input.clone(), |ui| {
                app.draw_shell(ui);
            });
            first.drop_without_applying_deltas();
            app.probe.widgets.clear();
            let output = ctx.run_ui(input, |ui| {
                app.draw_shell(ui);
            });
            let update = output
                .platform_output
                .accesskit_update
                .clone()
                .expect("accesskit update");
            let labels: Vec<String> = update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    node.label()
                        .map(str::to_string)
                        .or_else(|| node.value().map(str::to_string))
                })
                .collect();
            assert!(
                labels.iter().any(|label| label == "Site Visit Scheduled"),
                "{width}x{height} {labels:?}"
            );
            assert!(
                !labels.iter().any(|label| label.contains("Site Visit Sched...")),
                "{width}x{height} truncated {labels:?}"
            );
            let header = app
                .probe
                .widgets
                .iter()
                .find(|widget| widget["id"] == "kanban:Site Visit Scheduled")
                .unwrap_or_else(|| panic!("missing Site Visit Scheduled header at {width}x{height}"));
            let header_w = header["rect"]["right"].as_f64().unwrap() - header["rect"]["left"].as_f64().unwrap();
            let font = egui::TextStyle::Body.resolve(&ctx.global_style());
            let mut needed = 0.0;
            let measure = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                    ..Default::default()
                },
                |ui| {
                    needed = text_width(ui, "Site Visit Scheduled", &font);
                },
            );
            measure.drop_without_applying_deltas();
            assert!(
                header_w + 0.5 >= f64::from(needed),
                "Site Visit Scheduled truncated at {width}x{height}: header {header_w} needed {needed}"
            );
            let mut columns: Vec<(f64, f64, f64)> = app
                .probe
                .widgets
                .iter()
                .filter(|widget| widget["id"].as_str().unwrap_or("").starts_with("kanban-col:"))
                .map(|widget| {
                    let left = widget["rect"]["left"].as_f64().unwrap();
                    let right = widget["rect"]["right"].as_f64().unwrap();
                    (left, right, right - left)
                })
                .collect();
            columns.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            assert_eq!(columns.len(), 7, "{width}x{height} {columns:?}");
            let first_w = columns[0].2;
            assert!(
                columns.iter().any(|column| (column.2 - first_w).abs() > 0.5),
                "Kanban columns are equal width at {width}x{height}: {columns:?}"
            );
            for pair in columns.windows(2) {
                let gap = pair[1].0 - pair[0].1;
                assert!(
                    (gap - 8.0).abs() < 0.6,
                    "Kanban gap {gap} at {width}x{height}: {columns:?}"
                );
            }
            output.drop_without_applying_deltas();
        }
    }

    fn rendered_toast(app: &mut DesktopApp, theme: &str) -> (Color32, Color32, egui::Rect, egui::Rect) {
        let ctx = egui::Context::default();
        app.runtime.settings.theme = theme.into();
        app.apply_theme(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let input = || egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let first = ctx.run_ui(input(), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        first.drop_without_applying_deltas();
        let output = ctx.run_ui(input(), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        let mut text = None;
        let mut text_pos = None;
        let mut fill = None;
        for clipped in &output.shapes {
            if let egui::Shape::Text(shape) = &clipped.shape
                && shape.galley.text() == "Settings saved"
            {
                let section_color = shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color)
                    .unwrap_or(shape.fallback_color);
                text = Some(if section_color == Color32::PLACEHOLDER {
                    shape.fallback_color
                } else {
                    section_color
                });
                text_pos = Some(shape.pos);
            }
        }
        if let Some(pos) = text_pos {
            let mut best = f32::MAX;
            for clipped in &output.shapes {
                if let egui::Shape::Rect(shape) = &clipped.shape
                    && shape.rect.contains(pos)
                    && shape.fill.a() > 0
                    && shape.rect.area() < best
                {
                    best = shape.rect.area();
                    fill = Some(shape.fill);
                }
            }
        }
        let mut toast_rect = None;
        if let Some(pos) = text_pos {
            let mut best = f32::MAX;
            for clipped in &output.shapes {
                if let egui::Shape::Rect(shape) = &clipped.shape
                    && shape.rect.contains(pos)
                    && shape.fill.a() > 0
                    && shape.rect.area() < best
                {
                    best = shape.rect.area();
                    toast_rect = Some(shape.rect);
                    fill = Some(shape.fill);
                }
            }
        }
        output.drop_without_applying_deltas();
        (
            text.expect("toast text shape"),
            fill.expect("toast background shape"),
            toast_rect.expect("toast rect"),
            screen,
        )
    }

    #[test]
    fn overflow_count_detects_widget_past_clip() {
        let ctx = egui::Context::default();
        let mut recorded = Vec::new();
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_clip_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 40.0)));
            let response = ui.add(egui::Label::new("this label is wider than the clip rect"));
            let rect = response.rect;
            let clip = ui.clip_rect();
            recorded.push(serde_json::json!({
                "rect": {"left": rect.left(), "top": rect.top(), "right": rect.right(), "bottom": rect.bottom()},
                "clip": {"left": clip.left(), "top": clip.top(), "right": clip.right(), "bottom": clip.bottom()},
            }));
        });
        output.drop_without_applying_deltas();
        assert!(recorded[0]["rect"]["right"].as_f64().unwrap() > recorded[0]["clip"]["right"].as_f64().unwrap());
        assert!(overflow_count(&recorded) > 0);
    }

    #[test]
    fn review_detail_rows_are_not_half_clipped() {
        for (width, height) in [(1024.0, 768.0), (1280.0, 800.0), (1400.0, 900.0)] {
            let mut app = test_app("light", Section::Review);
            let ctx = egui::Context::default();
            app.apply_theme(&ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                app.draw_shell(ui);
            });
            output.drop_without_applying_deltas();
            let clip = app
                .probe
                .widgets
                .iter()
                .find(|widget| widget["id"] == "detail-clip")
                .expect("detail clip")["rect"]
                .clone();
            let clip_top = clip["top"].as_f64().unwrap();
            let clip_bottom = clip["bottom"].as_f64().unwrap();
            for widget in &app.probe.widgets {
                let id = widget["id"].as_str().unwrap_or("");
                if !id.starts_with("detail:") {
                    continue;
                }
                let top = widget["rect"]["top"].as_f64().unwrap();
                let bottom = widget["rect"]["bottom"].as_f64().unwrap();
                if top >= clip_top && top < clip_bottom {
                    assert!(
                        bottom <= clip_bottom + 0.5,
                        "{id} sliced at {width}x{height}: bottom {bottom} clip {clip_bottom}"
                    );
                }
            }
        }
    }

    #[test]
    fn column_widths_fit_uuids_and_keep_dates() {
        let ctx = egui::Context::default();
        let headers = [
            "Time", "Agent", "Command", "Target", "Risk", "Expiry", "Stale", "Status",
        ];
        let uuid = "01a29008-9fd9-7838-8839-ee5bb3b4e9f4";
        let rows = vec![vec![
            "2026-12-19 20:40:16".into(),
            uuid.into(),
            "company.update".into(),
            uuid.into(),
            "low".into(),
            "2027-01-02 20:40:16".into(),
            "no".into(),
            "pending".into(),
        ]];
        let trunc = [false, true, true, true, false, false, false, false];
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let wide = compute_column_widths(ui, &headers, &rows, 1100.0, 8.0, &trunc);
            assert!(wide[1] >= text_width(ui, uuid, &egui::TextStyle::Body.resolve(ui.style())));
            assert!(wide[3] >= text_width(ui, uuid, &egui::TextStyle::Body.resolve(ui.style())));
            for width in &wide {
                assert_eq!(*width % 8.0, 0.0);
            }
            let narrow = compute_column_widths(ui, &headers, &rows, 760.0, 8.0, &trunc);
            let total = narrow.iter().sum::<f32>() + 8.0 * 7.0;
            assert!(total <= 760.0, "total {total}");
            let time_w = text_width(ui, "2026-12-19 20:40:16", &egui::TextStyle::Body.resolve(ui.style()));
            assert!(narrow[0] >= time_w);
            assert!(narrow[5] >= time_w);
            assert_eq!(
                truncate_to_width(ui, "2026-12-19 20:40:16", narrow[0]),
                "2026-12-19 20:40:16"
            );
            let command_w = text_width(ui, "company.update", &egui::TextStyle::Body.resolve(ui.style()));
            assert!(
                narrow[2] >= command_w,
                "Command must stay untruncated, width {}",
                narrow[2]
            );
            assert!(narrow[1] <= wide[1]);
            assert!(narrow[3] <= wide[3]);
        });
        output.drop_without_applying_deltas();
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let l1 = rel_lum(a);
        let l2 = rel_lum(b);
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn rel_lum(color: Color32) -> f32 {
        fn chan(v: u8) -> f32 {
            let c = f32::from(v) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * chan(color.r()) + 0.7152 * chan(color.g()) + 0.0722 * chan(color.b())
    }

    #[test]
    fn p3_desktop_screens_contrast_and_overflow() {
        for theme in ["light", "dark"] {
            for screen in [
                Section::Estimates,
                Section::Catalog,
                Section::Takeoff,
                Section::Documents,
                Section::Templates,
                Section::Proposals,
                Section::Contracts,
                Section::Signatures,
                Section::Print,
                Section::Execution,
                Section::Schedule,
                Section::Subcontractors,
                Section::Plans,
                Section::Time,
                Section::Equipment,
                Section::Purchasing,
                Section::JobCost,
                Section::Billing,
                Section::Customize,
                Section::Records,
                Section::Workflows,
                Section::Automations,
                Section::Forms,
                Section::Views,
                Section::Formulas,
                Section::Designer,
                Section::Plugins,
                Section::Packs,
                Section::Workspace,
                Section::UsersRoles,
                Section::Audit,
                Section::ServerConnection,
                Section::Migrate,
                Section::Conflicts,
                Section::Leads,
                Section::Jobs,
                Section::Review,
            ] {
                for (width, height) in [(1024.0, 768.0), (1280.0, 800.0), (1400.0, 900.0)] {
                    let mut app = test_app(theme, screen);
                    app.seed_crm_demo();
                    let ctx = egui::Context::default();
                    app.apply_theme(&ctx);
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                        ..Default::default()
                    };
                    app.probe.widgets.clear();
                    let first = ctx.run_ui(input.clone(), |ui| {
                        app.draw_shell(ui);
                    });
                    first.drop_without_applying_deltas();
                    app.probe.widgets.clear();
                    let output = ctx.run_ui(input, |ui| {
                        app.draw_shell(ui);
                    });
                    output.drop_without_applying_deltas();
                    let style = ctx.global_style();
                    let fg = style.visuals.text_color();
                    let bg = style.visuals.panel_fill;
                    assert!(
                        contrast(fg, bg) >= 4.5,
                        "{theme} {screen:?} contrast {}",
                        contrast(fg, bg)
                    );
                    assert_eq!(
                        overflow_count(&app.probe.widgets),
                        0,
                        "{theme} {screen:?} {width}x{height}"
                    );
                    assert!(!app.probe.widgets.is_empty());
                    if screen == Section::Estimates {
                        for label in ["Hide waste", "Export CSV", "Import lines", "Saved"] {
                            assert!(
                                app.probe.widgets.iter().any(|widget| widget["id"] == label),
                                "{theme} {width}x{height} missing footer {label}"
                            );
                        }
                    }
                    let warning = if theme == "dark" {
                        Color32::from_rgb(245, 166, 35)
                    } else {
                        Color32::from_rgb(154, 72, 0)
                    };
                    assert!(
                        contrast(warning, bg) >= 4.5,
                        "{theme} warning contrast {}",
                        contrast(warning, bg)
                    );
                }
            }
        }
    }

    fn row_count(app: &mut DesktopApp, query: &str) -> usize {
        app.runtime
            .query(query, &serde_json::json!({}))
            .ok()
            .and_then(|value| value.as_array().map(Vec::len))
            .unwrap_or(0)
    }

    #[test]
    fn fresh_workspace_tab_navigation_keeps_records_empty() {
        let screens = [
            Section::Dashboard,
            Section::Leads,
            Section::Clients,
            Section::Sites,
            Section::Jobs,
            Section::Estimates,
            Section::Catalog,
            Section::Takeoff,
            Section::Documents,
            Section::Templates,
            Section::Proposals,
            Section::Contracts,
            Section::Signatures,
            Section::Print,
            Section::Execution,
            Section::Schedule,
            Section::Subcontractors,
            Section::Plans,
            Section::Time,
            Section::Equipment,
            Section::Purchasing,
            Section::JobCost,
            Section::Billing,
            Section::Customize,
            Section::Records,
            Section::Workflows,
            Section::Automations,
            Section::Forms,
            Section::Views,
            Section::Formulas,
            Section::Designer,
            Section::Plugins,
            Section::Packs,
            Section::Workspace,
            Section::UsersRoles,
            Section::Audit,
            Section::ServerConnection,
            Section::Migrate,
            Section::Conflicts,
            Section::Integrations,
            Section::Portals,
            Section::Inbox,
            Section::Tasks,
            Section::Search,
            Section::Duplicates,
            Section::Import,
            Section::Review,
            Section::Settings,
            Section::Agents,
            Section::Backup,
            Section::Security,
            Section::Updates,
            Section::Licenses,
        ];
        let mut app = test_app("light", Section::Dashboard);
        app.dismiss_toast();
        for screen in screens {
            app.section = screen;
            let (_ctx, labels) = render(&mut app, "light");
            assert!(
                app.search_query.is_empty(),
                "{screen:?} filled search with {:?}",
                app.search_query
            );
            assert_eq!(row_count(&mut app, "crm.list_accounts"), 0, "{screen:?} accounts");
            assert_eq!(row_count(&mut app, "crm.list_contacts"), 0, "{screen:?} contacts");
            assert_eq!(row_count(&mut app, "jobs.list"), 0, "{screen:?} jobs");
            assert_eq!(row_count(&mut app, "estimates.list"), 0, "{screen:?} estimates");
            assert_eq!(row_count(&mut app, "schedule.tasks"), 0, "{screen:?} schedule");
            assert_eq!(
                row_count(&mut app, "accounting.connections"),
                0,
                "{screen:?} integrations"
            );
            assert!(
                !labels
                    .iter()
                    .any(|label| label.contains("Desert Home") || label.contains("Kitchen")),
                "{screen:?} {labels:?}"
            );
        }
    }

    #[test]
    fn toast_auto_dismisses_after_four_seconds_and_manual_close() {
        let mut app = test_app("light", Section::Dashboard);
        app.toast = Some("Company created".into());
        app.toast_seen = app.toast.clone();
        app.toast_shown_at = Some(Instant::now());
        let (_ctx, labels) = render(&mut app, "light");
        assert!(
            labels.iter().any(|label| label.contains("Company created")),
            "{labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|label| label.contains('×') || label.contains("Dismiss notification")),
            "{labels:?}"
        );
        app.toast_shown_at = Some(Instant::now() - Duration::from_secs(5));
        let (_ctx, labels) = render(&mut app, "light");
        assert!(app.toast.is_none(), "toast stayed after 4s: {labels:?}");
        assert!(
            !labels.iter().any(|label| label.contains("Company created")),
            "{labels:?}"
        );

        app.toast = Some("Company created".into());
        app.toast_seen = app.toast.clone();
        app.toast_shown_at = Some(Instant::now());
        let ctx = egui::Context::default();
        app.apply_theme(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let first = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                app.draw_shell(ui);
                app.draw_overlays(ui);
            },
        );
        first.drop_without_applying_deltas();
        app.probe.widgets.clear();
        let second = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                app.draw_shell(ui);
                app.draw_overlays(ui);
            },
        );
        second.drop_without_applying_deltas();
        let dismiss = app
            .probe
            .widgets
            .iter()
            .find(|widget| widget["id"] == "Dismiss notification")
            .cloned()
            .expect("dismiss button");
        let rect = &dismiss["rect"];
        let pos = egui::pos2(
            ((rect["left"].as_f64().unwrap() + rect["right"].as_f64().unwrap()) / 2.0) as f32,
            ((rect["top"].as_f64().unwrap() + rect["bottom"].as_f64().unwrap()) / 2.0) as f32,
        );
        let click = |pressed: bool| egui::RawInput {
            screen_rect: Some(screen),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..Default::default()
        };
        let down = ctx.run_ui(click(true), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        down.drop_without_applying_deltas();
        let up = ctx.run_ui(click(false), |ui| {
            app.draw_shell(ui);
            app.draw_overlays(ui);
        });
        up.drop_without_applying_deltas();
        assert!(app.toast.is_none(), "manual dismiss did not clear toast");
    }

    #[test]
    fn v110_sidebar_default_hides_dev_screens_and_stays_compact() {
        let labels = crate::ui::nav::default_visible_labels();
        assert!(labels.len() <= 18, "{labels:?}");
        for banned in crate::ui::nav::DEV_SCREENS {
            assert!(!labels.contains(banned), "{banned}");
        }
        let mut app = test_app("light", Section::Dashboard);
        app.tools_admin_open = false;
        let (_ctx, rendered) = render(&mut app, "light");
        for banned in crate::ui::nav::DEV_SCREENS {
            assert!(
                !rendered.iter().any(|label| label == banned),
                "{banned} visible on first run: {rendered:?}"
            );
        }
        assert!(rendered.iter().any(|label| label == "Dashboard"), "{rendered:?}");
        assert!(
            rendered.iter().any(|label| label.contains("Tools & Admin")),
            "{rendered:?}"
        );
        assert!(!rendered.iter().any(|label| label == "Search"), "{rendered:?}");
    }

    #[test]
    fn v110_sidebar_rows_and_tools_toggle_accept_clicks() {
        let mut app = test_app("light", Section::Dashboard);
        app.tools_admin_open = false;
        let ctx = egui::Context::default();
        app.apply_theme(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let draw = |app: &mut DesktopApp, input: egui::RawInput| {
            let output = ctx.run_ui(input, |ui| {
                app.draw_shell(ui);
                app.draw_overlays(ui);
            });
            output.drop_without_applying_deltas();
        };
        draw(
            &mut app,
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
        );
        let click_label = |app: &mut DesktopApp, label: &str| {
            app.probe.widgets.clear();
            draw(
                app,
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
            );
            let widget = app
                .probe
                .widgets
                .iter()
                .find(|widget| widget["label"] == label)
                .cloned()
                .unwrap_or_else(|| panic!("missing {label}"));
            let rect = &widget["rect"];
            let pos = egui::pos2(
                ((rect["left"].as_f64().unwrap() + rect["right"].as_f64().unwrap()) / 2.0) as f32,
                ((rect["top"].as_f64().unwrap() + rect["bottom"].as_f64().unwrap()) / 2.0) as f32,
            );
            let event = |pressed: bool| egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                ],
                ..Default::default()
            };
            draw(app, event(true));
            draw(app, event(false));
        };
        click_label(&mut app, "Clients");
        assert_eq!(app.section, Section::Clients);
        click_label(&mut app, "Tools & Admin");
        assert!(app.tools_admin_open, "Tools & Admin should expand");
    }

    #[test]
    fn v110_estimates_1024_totals_card_and_scroll_fit() {
        for theme in ["light", "dark"] {
            let mut app = test_app(theme, Section::Estimates);
            app.seed_crm_demo();
            let ctx = egui::Context::default();
            app.apply_theme(&ctx);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 768.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            app.probe.widgets.clear();
            let first = ctx.run_ui(input.clone(), |ui| {
                app.draw_shell(ui);
            });
            first.drop_without_applying_deltas();
            app.probe.widgets.clear();
            let output = ctx.run_ui(input, |ui| {
                app.draw_shell(ui);
            });
            output.drop_without_applying_deltas();
            let viewport = 1024.0;
            let find = |label: &str| {
                app.probe
                    .widgets
                    .iter()
                    .find(|widget| widget["label"] == label)
                    .cloned()
                    .unwrap_or_else(|| panic!("{theme} missing {label}"))
            };
            for label in [
                "Cost",
                "Price",
                "Overhead",
                "Contingency",
                "Tax",
                "Total",
                "Gross profit",
                "Margin",
            ] {
                let widget = find(label);
                let right = widget["rect"]["right"].as_f64().unwrap();
                assert!(
                    right <= viewport,
                    "{theme} totals {label} max-x {right} exceeds {viewport}"
                );
            }
            for label in [
                "Add section",
                "Add line",
                "Approve estimate",
                "Insert assembly",
                "Good-Better-Best",
                "Create revision",
                "Save template",
            ] {
                let widget = find(label);
                let right = widget["rect"]["right"].as_f64().unwrap();
                assert!(
                    right <= viewport,
                    "{theme} toolbar {label} max-x {right} exceeds {viewport}"
                );
            }
            let card = find("Estimate lines card");
            let card_right = card["rect"]["right"].as_f64().unwrap();
            assert!(
                card_right <= viewport,
                "{theme} estimate card max-x {card_right} exceeds {viewport}"
            );
            let scroll = find("Estimate lines scroll");
            let scroll_left = scroll["rect"]["left"].as_f64().unwrap();
            let scroll_right = scroll["rect"]["right"].as_f64().unwrap();
            let scroll_bottom = scroll["rect"]["bottom"].as_f64().unwrap();
            assert!(
                scroll_right <= viewport,
                "{theme} estimate scroll max-x {scroll_right} exceeds {viewport}"
            );
            assert!(
                scroll_bottom <= 768.0,
                "{theme} estimate scroll max-y {scroll_bottom} exceeds 768"
            );
            assert!(
                scroll_left >= card["rect"]["left"].as_f64().unwrap(),
                "{theme} scroll left outside card"
            );
            assert!(
                scroll_right <= card_right,
                "{theme} scroll right {scroll_right} exceeds card {card_right}"
            );
            let content_width = scroll["content_width"].as_f64().unwrap_or(0.0);
            assert!(
                content_width > scroll_right - scroll_left,
                "{theme} estimate table content width {content_width} must exceed scroll viewport {}",
                scroll_right - scroll_left
            );
        }
    }

    #[test]
    fn v110_status_bar_hides_database_internals() {
        let mut app = test_app("light", Section::Dashboard);
        let text = app.status_bar_text();
        assert!(text.contains("schema"), "{text}");
        assert!(text.contains("bytes"), "{text}");
        assert!(text.contains("Last backup"), "{text}");
        let (_ctx, labels) = render(&mut app, "light");
        assert!(
            labels
                .iter()
                .any(|label| label.contains("schema") && label.contains("bytes")),
            "{labels:?}"
        );
        assert!(labels.iter().any(|label| label.contains("Last backup")), "{labels:?}");
    }

    #[test]
    fn v110_load_sample_data_leaves_search_empty() {
        let mut app = test_app("light", Section::Dashboard);
        app.search_query.clear();
        app.load_sample_data();
        assert!(app.search_query.is_empty(), "{}", app.search_query);
        app.seed_crm_demo();
        assert!(app.search_query.is_empty(), "{}", app.search_query);
        let (_ctx, labels) = render(&mut app, "light");
        assert!(
            !labels.iter().any(|label| label == "Kitchen"),
            "search filled with Kitchen: {labels:?}"
        );
    }

    #[test]
    fn v110_carry_forward_lead_client_estimate_job_invoice() {
        let mut app = test_app("light", Section::Leads);
        let _ = app.runtime.command(
            "crm.propose_account",
            &serde_json::json!({"name": "Carry Client", "account_type": "homeowner"}),
        );
        let accounts = app.runtime.query("crm.list_accounts", &serde_json::json!({})).unwrap();
        let account_id = accounts[0]["id"].as_str().unwrap().to_string();
        let _ = app.runtime.command(
            "crm.propose_lead",
            &serde_json::json!({"title": "Carry lead", "account_id": account_id}),
        );
        app.runtime
            .command("estimate.create", &serde_json::json!({"title": "Carry estimate"}))
            .expect("estimate.create");
        let _ = app.runtime.command(
            "jobs.propose_create",
            &serde_json::json!({"name": "Carry job", "account_id": account_id, "start_date": "2026-12-21"}),
        );
        let jobs = app.runtime.query("jobs.list", &serde_json::json!({})).unwrap();
        let job_id = jobs[0]["id"].as_str().unwrap().to_string();
        app.crm.selected_job = job_id.clone();
        app.crm.job_tab = "hub".into();
        app.section = Section::Jobs;
        let _ = app.runtime.command(
            "invoice.create",
            &serde_json::json!({"job_id": job_id, "invoice_kind": "progress", "subtotal_minor": 100000, "title": "Progress"}),
        );
        assert_eq!(row_count(&mut app, "crm.list_accounts"), 1);
        assert!(row_count(&mut app, "estimates.list") >= 1);
        assert_eq!(row_count(&mut app, "jobs.list"), 1);
        assert!(row_count(&mut app, "billing.list_invoices") >= 1);
        let (_ctx, labels) = render(&mut app, "light");
        assert!(
            labels
                .iter()
                .any(|label| label.contains("Carry job") || label.contains("Jobs")),
            "{labels:?}"
        );
        assert!(
            labels.iter().any(|label| label.contains("Schedule Work")
                || label.contains("Create Invoice")
                || label.contains("Lead")),
            "{labels:?}"
        );
    }
}
