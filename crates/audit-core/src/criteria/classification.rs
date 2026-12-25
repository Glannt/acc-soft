//! CR-044 §5 "Phân loại": the user's classes, each with "Nếu" conditions over
//! criteria. A record belongs to the first class whose conditions hold. The
//! names of the classes live in the workflow step, not here, so there is one
//! place to rename them; the step refuses to run when the two disagree.
//!
//! Pure like the rest of [`super`]; the app ships no class and no keyword.

use std::collections::{BTreeMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::ColumnSpec;
use import_engine::source_table::{CellValue, TableRecord};
use serde::{Deserialize, Serialize};

use super::conditional::{check_criterion, when_items};
use super::{
    Combination, Condition, CriteriaSet, Criterion, Expr, MAX_CONDITIONAL_CRITERIA, MAX_CONDITIONS,
    MAX_NAME_CHARS, Truth, cell_value, criterion_truth, problem, reads, valid_id,
};

pub const MAX_CLASSES: usize = 12;

/// One class: a record is of it when `when` holds and no class before does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Class {
    pub id: String,
    pub when: Vec<Condition>,
}

/// The conditions of a "Phân loại" step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Classification {
    /// Shown where configurations are listed; the step's result column.
    pub name: String,
    pub criteria: Vec<Criterion>,
    /// In the order they are tried.
    pub classes: Vec<Class>,
}

/// Where one record goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// Position in [`Classification::classes`].
    Class(usize),
    /// Every class was tried and none holds.
    Unclassified,
    /// A class could not be decided. Later classes are not tried: the record
    /// might belong to the undecided one.
    Insufficient,
}

impl Classification {
    /// Structural checks (no column types needed).
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            errors.push(problem(
                "CLASSIFICATION_NAME_INVALID",
                format!("Tên cột kết quả cần 1–{MAX_NAME_CHARS} ký tự."),
            ));
        }
        if self.criteria.is_empty() || self.criteria.len() > MAX_CONDITIONAL_CRITERIA {
            errors.push(problem(
                "CRITERIA_COUNT_INVALID",
                format!("Cần 1–{MAX_CONDITIONAL_CRITERIA} tiêu chí."),
            ));
        }
        let mut ids = HashSet::new();
        for criterion in &self.criteria {
            CriteriaSet::validate_criterion(criterion, &mut ids, &mut errors);
            check_criterion(criterion, &mut errors);
        }
        if self.classes.is_empty() || self.classes.len() > MAX_CLASSES {
            errors.push(problem(
                "CLASSES_COUNT_INVALID",
                format!("Cần 1–{MAX_CLASSES} loại."),
            ));
        }
        let mut class_ids = HashSet::new();
        for (index, class) in self.classes.iter().enumerate() {
            let place = index + 1;
            if !valid_id(&class.id) || !class_ids.insert(class.id.as_str()) {
                errors.push(problem(
                    "CLASS_ID_INVALID",
                    format!("Loại thứ {place}: mã không hợp lệ hoặc bị trùng."),
                ));
            }
            // Without conditions a class would take every record that reaches it.
            if class.when.is_empty() || class.when.len() > MAX_CONDITIONS {
                errors.push(problem(
                    "CLASS_CONDITIONS_COUNT_INVALID",
                    format!("Loại thứ {place}: cần 1–{MAX_CONDITIONS} điều kiện."),
                ));
            }
            if class
                .when
                .iter()
                .any(|c| !ids.contains(c.criterion.as_str()))
            {
                errors.push(problem(
                    "CLASS_CRITERION_UNKNOWN",
                    format!("Loại thứ {place}: có điều kiện chưa chọn tiêu chí."),
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Where each record goes, in the order of the table.
    ///
    /// # Errors
    ///
    /// The classification is invalid or does not fit the columns.
    pub fn place(
        &self,
        columns: &[ColumnSpec],
        records: &[TableRecord],
    ) -> Result<Vec<Placed>, Vec<ProfileError>> {
        self.validate()?;
        // The column checks of a criteria set, over the same criteria.
        CriteriaSet {
            name: self.name.clone(),
            criteria: self.criteria.clone(),
            combination: Combination::Classify,
            severity: BTreeMap::new(),
            message: String::new(),
        }
        .check_columns(columns)?;
        let classes: Vec<(Expr, Vec<&Criterion>)> = self
            .classes
            .iter()
            .map(|class| {
                let items = when_items(&class.when, &mut |id| Expr::Criterion {
                    id: id.to_string(),
                });
                let used = self
                    .criteria
                    .iter()
                    .filter(|c| class.when.iter().any(|w| w.criterion == c.id))
                    .collect();
                (Expr::And { items }, used)
            })
            .collect();
        Ok(records
            .iter()
            .map(|record| place_one(&classes, record))
            .collect())
    }
}

fn place_one(classes: &[(Expr, Vec<&Criterion>)], record: &TableRecord) -> Placed {
    for (index, (when, criteria)) in classes.iter().enumerate() {
        let truths: BTreeMap<&str, Truth> = criteria
            .iter()
            .map(|criterion| {
                let keys = reads(criterion);
                let values: Vec<&CellValue> =
                    keys.iter().map(|key| cell_value(record, key)).collect();
                (
                    criterion.id.as_str(),
                    criterion_truth(criterion, &keys, &values),
                )
            })
            .collect();
        match when.eval(&truths) {
            Truth::True => return Placed::Class(index),
            Truth::Unknown => return Placed::Insufficient,
            Truth::False => {}
        }
    }
    Placed::Unclassified
}
