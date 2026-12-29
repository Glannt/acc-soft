//! Audit rules for one business day of `KiotViet` data.
//!
//! `rules` holds pure functions over in-memory inputs; they never touch the
//! database (AGENTS.md §10). `repository` loads those inputs from the ledger
//! and stores the resulting audit run.
//!
//! The old fixed rules of CR-001 were replaced by user-built workflows: `docs/history.md` §12.

pub mod combine;
pub mod compare;
pub mod criteria;
pub mod definition_store;
mod excel_export;
pub mod finding;
pub mod grouping_migration;
pub mod input;
pub mod link;
pub mod operators;
pub mod passed;
pub mod read_files;
pub mod reconcile_profile;
pub mod reconcile_tables;
pub mod repository;
pub mod rules;
pub mod skipped;
pub mod user_steps;
pub mod workflow;
pub mod workflow_copy;
pub mod workflow_store;

pub use finding::{Finding, Severity};
