use serde::{Deserialize, Serialize};

use crate::{CompanyId, DeviceId, DomainError, EntityId};

/// Who performed a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    /// A human user.
    Human,
    /// An AI agent principal.
    Agent,
    /// An internal system job.
    System,
}

impl ActorType {
    /// Stable storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Agent => "agent",
            Self::System => "system",
        }
    }

    /// Parse storage text.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        match text {
            "human" => Ok(Self::Human),
            "agent" => Ok(Self::Agent),
            "system" => Ok(Self::System),
            other => Err(DomainError::Invalid(format!("unknown actor_type {other}"))),
        }
    }
}

/// Actor identifier (`local_users.id`, `agent_principals.id`, or the system id).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActorId(EntityId);

impl ActorId {
    /// Wrap an entity id.
    pub fn from_entity(id: EntityId) -> Self {
        Self(id)
    }

    /// Underlying entity id.
    pub fn entity(self) -> EntityId {
        self.0
    }

    /// Canonical string.
    pub fn to_canonical(self) -> String {
        self.0.to_canonical()
    }

    /// Parse canonical text.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        Ok(Self(EntityId::parse(text)?))
    }
}

/// Approval state of a business row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    /// Agent-created draft that is not yet submitted.
    Draft,
    /// Waiting for a human decision.
    PendingApproval,
    /// Approved and included in official totals.
    Approved,
    /// Rejected by a human.
    Rejected,
}

impl ApprovalStatus {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::PendingApproval => "pending_approval",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }

    /// Parse storage text.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        match text {
            "draft" => Ok(Self::Draft),
            "pending_approval" => Ok(Self::PendingApproval),
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            other => Err(DomainError::Invalid(format!("unknown approval_status {other}"))),
        }
    }
}

/// Explicit scopes granted to an actor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeSet {
    /// Allowed scope keys.
    pub allow: Vec<String>,
    /// Denied scope keys. Deny wins.
    pub deny: Vec<String>,
}

impl ScopeSet {
    /// True when `scope` is allowed and not denied.
    pub fn allows(&self, scope: &str) -> bool {
        if self.deny.iter().any(|s| s == scope || s == "*") {
            return false;
        }
        self.allow.iter().any(|s| s == scope || s == "*")
    }
}

/// Dollar, rate, and proposal limits for an agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorLimits {
    /// Maximum minor units on one proposal.
    pub max_amount_per_proposal_minor: Option<i64>,
    /// Maximum minor units per day.
    pub max_amount_per_day_minor: Option<i64>,
    /// Calls per minute.
    pub max_calls_per_minute: Option<u32>,
    /// Calls per day.
    pub max_calls_per_day: Option<u32>,
    /// Proposals per day.
    pub max_proposals_per_day: Option<u32>,
}

/// Context carried by every command and query (G-17).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorContext {
    /// Actor kind.
    pub actor_type: ActorType,
    /// Actor id.
    pub actor_id: ActorId,
    /// Company.
    pub company_id: CompanyId,
    /// Device.
    pub device_id: DeviceId,
    /// Scopes.
    pub scopes: ScopeSet,
    /// Limits.
    pub limits: ActorLimits,
    /// When true, validate and preview, then roll back.
    pub dry_run: bool,
    /// Optional idempotency key.
    pub idempotency_key: Option<String>,
    /// Request id for audit.
    pub request_id: String,
}

impl ActorContext {
    /// Human context with full scopes, used by the desktop UI.
    pub fn human(actor_id: ActorId, company_id: CompanyId, device_id: DeviceId) -> Self {
        Self {
            actor_type: ActorType::Human,
            actor_id,
            company_id,
            device_id,
            scopes: ScopeSet {
                allow: vec!["*".into()],
                deny: vec![],
            },
            limits: ActorLimits::default(),
            dry_run: false,
            idempotency_key: None,
            request_id: "local".into(),
        }
    }
}
