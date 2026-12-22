//! Headless Command/Query Layer. The only write entry point for UI, agents, and later servers.

mod agents;
mod auth;
mod bus;
mod error;
mod foundation;
mod phase1;
mod phase10;
mod phase11;
mod phase2;
mod phase3;
mod phase4;
mod phase5;
mod phase6;
mod phase7;
mod phase8;
mod phase9;
mod policy;
mod proposals;
mod traits;

pub use auth::{actor_from_token_hash, actor_from_token_hash_at};
pub use bus::{CommandBus, CommandOutcome, Preview, QueryBus};
pub use error::{CommandError, ErrorCode};
pub use foundation::{CompanyUpdate, CreateCompany, FinancialPriceEdit, GetCompany, financial_totals_query};
pub use phase10::reset_mocks;
pub use policy::{PolicyDecision, RiskClass, classify};
pub use proposals::{approve_proposal, edit_and_approve, reject_proposal};
pub use traits::{Command, Query, command_registry, find_command, find_query, query_registry};

use ca_core_domain::ActorContext;
use ca_storage_core::Clock;
use ca_storage_sqlite::Db;

/// Runtime handle shared by command and query buses.
pub struct AppEngine<'a> {
    /// Database.
    pub db: &'a mut Db,
    /// Clock.
    pub clock: &'a dyn Clock,
}

/// Execute a named command with an actor context.
pub fn execute_named(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    input: &serde_json::Value,
) -> Result<CommandOutcome, CommandError> {
    CommandBus::new().execute(engine, actor, name, input)
}
