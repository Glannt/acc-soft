//! Workflow engine for the `KiotViet` audit (WF-SPEC-001, ADR-011).
//!
//! A workflow is data: nodes from a closed catalog joined by typed edges.
//! This crate knows no accounting; nodes call `import-engine` and
//! `audit-core`. W1 step 1 (WF-010): model, catalog and validator.

pub mod catalog;
pub mod execute;
pub mod model;
mod validate;

pub use model::{Edge, Node, PortRef, Workflow};
pub use validate::{
    ValidatedWorkflow, WorkflowError, findings_reach_store, validate, validate_json,
};
