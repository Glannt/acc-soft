//! Audit rules for one business day of `KiotViet` data.
//!
//! `rules` holds pure functions over in-memory inputs; they never touch the
//! database (AGENTS.md §10). `repository` loads those inputs from the ledger
//! and stores the resulting audit run.
//!
//! Active rules and their approval: `docs/change-requests/CR-001-owner-directed-audit-rules.md`.

pub mod compare;
pub mod criteria;
pub mod definition_store;
pub mod finding;
pub mod grouping_migration;
pub mod input;
pub mod operators;
pub mod reconcile_profile;
pub mod reconcile_tables;
pub mod repository;
pub mod rules;
pub mod user_steps;
pub mod workflow;
pub mod workflow_store;

pub use finding::{Finding, Severity};
