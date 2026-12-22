use ca_core_domain::{ActorContext, ActorType};
use serde::{Deserialize, Serialize};

/// Risk class stored on a proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskClass {
    /// Low-risk draft.
    Low,
    /// Touches money.
    Money,
    /// Would send a message.
    OutboundMessage,
    /// Deletes data.
    Destructive,
    /// Changes permissions.
    Permission,
}

impl RiskClass {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Money => "money",
            Self::OutboundMessage => "outbound_message",
            Self::Destructive => "destructive",
            Self::Permission => "permission",
        }
    }
}

/// Policy outcome for one command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyDecision {
    /// Apply immediately.
    Direct,
    /// Stage a proposal.
    RequiresApproval,
    /// Refuse.
    Denied,
}

/// Classify a command for this actor.
pub fn classify(actor: &ActorContext, command: &str) -> (PolicyDecision, RiskClass) {
    let risk = risk_of(command);
    match actor.actor_type {
        ActorType::Human | ActorType::System => {
            if command.starts_with("agent_scope.") || command == "agent.limits_update" {
                (PolicyDecision::Direct, RiskClass::Permission)
            } else {
                (PolicyDecision::Direct, risk)
            }
        }
        ActorType::Agent => {
            if matches!(
                command,
                "proposal.approve"
                    | "proposal.reject"
                    | "proposal.edit_and_approve"
                    | "agent_proposal.approve"
                    | "estimate.approve"
                    | "estimate.convert"
                    | "proposal.send"
                    | "proposal.mark_accepted"
                    | "proposal.mark_declined"
                    | "proposal.expire"
                    | "signature.request"
                    | "signature.capture"
                    | "signature.sign"
                    | "signature.decline"
                    | "signature.void"
                    | "change_order.approve"
                    | "change_order.void"
                    | "change_order.reject"
                    | "compliance.override"
                    | "pay_run.approve"
                    | "pay_run.mark_paid"
                    | "pay_run.release"
                    | "notice.send"
                    | "work_order.issue"
                    | "bid.award"
                    | "time.approve"
                    | "time.unapprove"
                    | "bill.approve"
                    | "bill.match"
                    | "invoice.post"
                    | "invoice.void"
                    | "payment.record"
                    | "progress.approve"
                    | "retainage.release"
                    | "job_cost.forecast"
                    | "expense.approve"
                    | "po.issue"
                    | "meta.entity_create"
                    | "meta.entity_update"
                    | "meta.field_create"
                    | "meta.field_update"
                    | "meta.field_archive"
                    | "meta.field_reorder"
                    | "workflow.create"
                    | "workflow.add_state"
                    | "workflow.add_transition"
                    | "automation.create"
                    | "automation.add_action"
                    | "form.save"
                    | "view.save"
                    | "pack.install"
                    | "pack.upgrade"
                    | "pack.uninstall"
                    | "pack.export"
                    | "plugin.install"
                    | "plugin.enable"
                    | "plugin.disable"
                    | "plugin.uninstall"
                    | "plugin.run"
                    | "webhook.subscribe"
                    | "api_token.create"
                    | "approval.decide"
                    | "comms.send"
                    | "comms.send_outbox"
                    | "accounting.post"
                    | "accounting.worker_tick"
                    | "payments.create_link"
                    | "payments.refund"
                    | "payments.webhook"
            ) {
                return (PolicyDecision::Denied, RiskClass::Permission);
            }
            if command == "proposal.render_preview" {
                return (PolicyDecision::Direct, RiskClass::Low);
            }
            if command.starts_with("agent_scope.") || command.starts_with("agent.limits") {
                return (PolicyDecision::Denied, RiskClass::Permission);
            }
            if command == "company.create" || command == "install.first_run" || command.starts_with("agent.") {
                return (PolicyDecision::Denied, RiskClass::Permission);
            }
            match risk {
                RiskClass::Low if command.ends_with(".draft") || command.ends_with(".get") => {
                    (PolicyDecision::Direct, risk)
                }
                RiskClass::Low => (PolicyDecision::RequiresApproval, risk),
                _ => (PolicyDecision::RequiresApproval, risk),
            }
        }
    }
}

/// Fail closed: agents need an explicit allow, and deny wins.
pub fn authorize_command(actor: &ActorContext, command: &str) -> Result<(), crate::CommandError> {
    if actor.actor_type != ActorType::Agent {
        return Ok(());
    }
    if scope_denied(actor, command) || !scope_allowed(actor, command) {
        return Err(crate::CommandError::forbidden(format!("scope {command} denied")));
    }
    Ok(())
}

/// Queries use the same fail-closed scope check for agents.
pub fn authorize_query(actor: &ActorContext, query: &str) -> Result<(), crate::CommandError> {
    authorize_command(actor, query)
}

fn scope_denied(actor: &ActorContext, name: &str) -> bool {
    let domain = name.split('.').next().unwrap_or(name);
    actor
        .scopes
        .deny
        .iter()
        .any(|scope| scope == name || scope == domain || scope == "*")
}

fn scope_allowed(actor: &ActorContext, name: &str) -> bool {
    if actor.scopes.allow.is_empty() {
        return false;
    }
    let domain = name.split('.').next().unwrap_or(name);
    actor
        .scopes
        .allow
        .iter()
        .any(|scope| scope == name || scope == domain || scope == "*")
}

fn risk_of(command: &str) -> RiskClass {
    if command.contains("price")
        || command.contains("invoice")
        || command.contains("estimate")
        || command.contains("payment")
        || command.contains("proposal")
        || command.contains("contract")
        || command.contains("change_order")
        || command.contains("pay_run")
        || command.contains("work_order")
        || command.contains("pay_app")
        || command.contains("po.")
        || command.contains("bill.")
        || command.contains("billing.")
        || command.contains("job_cost")
        || command.contains("payment")
        || command.contains("credit")
        || command.contains("refund")
        || command == "accounting.post"
    {
        RiskClass::Money
    } else if command.contains("send")
        || command.contains("email")
        || command.contains("sms")
        || command.starts_with("comms.")
    {
        RiskClass::OutboundMessage
    } else if command.contains("delete") || command.contains("merge") || command.contains("rollback") {
        RiskClass::Destructive
    } else if command.contains("scope") || command.contains("permission") || command.contains("limits") {
        RiskClass::Permission
    } else {
        RiskClass::Low
    }
}
