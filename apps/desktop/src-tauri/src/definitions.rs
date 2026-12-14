//! User-defined definitions for the canvas (CR-002): Excel file schemas
//! ("Tệp Excel", WF-073) and reconcile sets ("Đối soát", WF-077), saved as
//! versioned drafts in the definition store. Approval and activation come
//! with WF-079. Definitions hold column labels and settings typed by the
//! user, never cell values.

use std::path::PathBuf;

use audit_core::criteria::{self, Combination, CriteriaSet, RecordResult, Rule};
use audit_core::definition_store::{self, DefinitionError, DefinitionKind, StoredDefinition};
use audit_core::reconcile_tables::{self, ReconcileSet, ReconcileTable, Side};
use audit_core::user_steps::{self, TableGroup};
use import_engine::persist::file_name_of;
use import_engine::source_schema::{ColumnSpec, SourceSchema};
use import_engine::source_table::{self, TableIssue};
use import_engine::workbook::read_sheet;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::AppState;
use crate::commands::{CommandError, lock_database};
use crate::workflows::EditorSourceView;

/// One stored version of a definition.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionView {
    pub key: String,
    pub version: i64,
    pub status: &'static str,
    /// The validated definition as saved (its own snake_case JSON format).
    pub definition: serde_json::Value,
    pub sha256: String,
    pub change_reason: Option<String>,
    pub created_at: String,
    /// Excel file schemas only: every column the file gives, including the
    /// fixed columns of the end-of-day preset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ColumnSpec>>,
}

fn view(stored: StoredDefinition) -> DefinitionView {
    DefinitionView {
        key: stored.key,
        version: stored.version,
        status: stored.status.as_str(),
        definition: stored.definition,
        sha256: stored.sha256,
        change_reason: stored.change_reason,
        created_at: stored.created_at,
        columns: None,
    }
}

fn with_columns(mut view: DefinitionView) -> DefinitionView {
    if let Ok(schema) = serde_json::from_value::<SourceSchema>(view.definition.clone()) {
        view.columns = Some(schema.effective_columns());
    }
    view
}

fn store_error(error: &DefinitionError) -> CommandError {
    if let DefinitionError::Sqlite(inner) = error {
        return CommandError::database("Không đọc được định nghĩa", inner);
    }
    CommandError {
        code: error.code(),
        message: error.to_string(),
    }
}

fn list(
    state: &State<'_, AppState>,
    kind: DefinitionKind,
) -> Result<Vec<DefinitionView>, CommandError> {
    let database = lock_database(state)?;
    definition_store::latest(&database.conn, kind)
        .map(|all| all.into_iter().map(view).collect())
        .map_err(|error| store_error(&error))
}

/// Saves `definition` over the newest version of `key` (v1 when new) and
/// returns it (CR-023 §3.5).
fn save(
    state: &State<'_, AppState>,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    definition: &serde_json::Value,
    reason: Option<&str>,
) -> Result<DefinitionView, CommandError> {
    let key = key.trim();
    let mut database = lock_database(state)?;
    // CR-023 §3.5: "Lưu" rewrites the newest version; no version is made.
    let version =
        definition_store::save_overwrite(&mut database.conn, actor, kind, key, definition, reason)
            .map_err(|error| store_error(&error))?;
    log::info!(
        "definition saved: kind={} key={key} version={version}",
        kind.as_str()
    );
    definition_store::load(&database.conn, kind, key, version)
        .map(view)
        .map_err(|error| store_error(&error))
}

/// One column of a chosen workbook (WF-082).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectedColumnView {
    pub letter: String,
    pub label: Option<String>,
    /// Display only (CR-003 Q-1): never stored or logged.
    pub examples: Vec<String>,
    pub suggested_type: Option<import_engine::source_schema::ColumnType>,
}

/// The columns of a chosen workbook (WF-082).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbookColumnsView {
    pub file_name: String,
    pub sheet: String,
    pub header_row: Option<u32>,
    pub first_data_row: u32,
    pub columns: Vec<InspectedColumnView>,
    pub truncated: bool,
}

/// Lists the columns of the first sheet of `path` for the Excel-file modal:
/// labels when it has a header row, else letters with example values; a
/// suggested type per column. Logs only counts.
#[tauri::command]
pub fn inspect_workbook_columns(
    path: String,
    state: State<'_, AppState>,
) -> Result<WorkbookColumnsView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let path = PathBuf::from(path);
    let file_name = file_name_of(&path);
    let (sheet, range) =
        import_engine::workbook::read_first_sheet(&path).map_err(|error| CommandError {
            code: error.code(),
            message: format!("Không đọc được tệp “{file_name}”."),
        })?;
    let found =
        import_engine::column_inspect::inspect_columns(&range).ok_or_else(|| CommandError {
            code: "WORKBOOK_EMPTY",
            message: "Trang tính đầu tiên không có dòng nào có số liệu.".to_string(),
        })?;
    log::info!(
        "inspect_workbook_columns: {} columns, header {}",
        found.columns.len(),
        found.header_row.is_some()
    );
    Ok(WorkbookColumnsView {
        file_name,
        sheet,
        header_row: found.header_row,
        first_data_row: found.first_data_row,
        truncated: found.truncated,
        columns: found
            .columns
            .into_iter()
            .map(|c| InspectedColumnView {
                letter: c.letter,
                label: c.label,
                examples: c.examples,
                suggested_type: c.suggested_type,
            })
            .collect(),
    })
}

/// The newest version of every Excel file schema.
#[tauri::command]
pub fn list_source_schemas(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    list(&state, DefinitionKind::SourceSchema)
        .map(|all| all.into_iter().map(with_columns).collect())
}

/// Saves an Excel file schema as a new draft version.
#[tauri::command]
pub fn save_source_schema(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::WorkflowEdit)?;
    save(
        &state,
        &actor,
        DefinitionKind::SourceSchema,
        &key,
        &definition,
        reason.as_deref(),
    )
    .map(with_columns)
}

/// The newest version of every reconcile set.
#[tauri::command]
pub fn list_reconcile_sets(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    list(&state, DefinitionKind::ReconcileSet)
}

/// Saves a reconcile set as a new draft version.
#[tauri::command]
pub fn save_reconcile_set(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::ConfigReconcileEdit)?;
    save(
        &state,
        &actor,
        DefinitionKind::ReconcileSet,
        &key,
        &definition,
        reason.as_deref(),
    )
}

/// One side of a preview: a sample file read through a schema.
#[derive(Debug, Deserialize)]
pub struct PreviewSource {
    pub path: String,
    pub schema: serde_json::Value,
    /// CR-027: the "Gom nhóm" step between the file and the step previewed.
    #[serde(default)]
    pub group: Option<TableGroup>,
}

/// How a sample file was read.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSide {
    pub file_name: String,
    pub sheet: String,
    pub records: usize,
    pub issues: Vec<TableIssue>,
}

/// A reconciliation table built from two sample files, not stored (WF-077).
/// `table` is `None` when a file has a blocking issue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcilePreview {
    pub left: PreviewSide,
    pub right: PreviewSide,
    pub table: Option<ReconcileTable>,
}

fn invalid(details: Vec<import_engine::profile::ProfileError>) -> CommandError {
    store_error(&DefinitionError::Invalid(details))
}

/// A sample file read through its schema and, when given, grouped (CR-027):
/// the table's columns and records.
fn read_table(
    source: &PreviewSource,
) -> Result<(PreviewSide, Vec<ColumnSpec>, source_table::SourceTable), CommandError> {
    let (schema, side, table) = read_source(source)?;
    let columns = schema.effective_columns();
    match &source.group {
        Some(group) => {
            let (columns, table) =
                user_steps::group_table(&columns, &table, group).map_err(invalid)?;
            Ok((side, columns, table))
        }
        None => Ok((side, columns, table)),
    }
}

fn read_source(
    source: &PreviewSource,
) -> Result<(SourceSchema, PreviewSide, source_table::SourceTable), CommandError> {
    let schema: SourceSchema =
        serde_json::from_value(source.schema.clone()).map_err(|_| CommandError {
            code: "DEFINITION_INVALID",
            message: "Khai báo cột không đúng định dạng.".to_string(),
        })?;
    schema.validate().map_err(invalid)?;
    let path = PathBuf::from(&source.path);
    let file_name = file_name_of(&path);
    let (sheet, range) = read_sheet(&path, &schema.sheet).map_err(|error| CommandError {
        code: error.code(),
        message: format!("Không đọc được tệp “{file_name}”."),
    })?;
    let table = source_table::read_table(&range, &sheet, &schema);
    let side = PreviewSide {
        file_name,
        sheet,
        records: table.records.len(),
        issues: table.issues.clone(),
    };
    Ok((schema, side, table))
}

/// Reads one sample file through a schema, not stored: record count and
/// issues (WF-087: e.g. end-of-day rows left out). Carries no cell values.
#[tauri::command]
pub fn preview_source_table(
    source: PreviewSource,
    state: State<'_, AppState>,
) -> Result<PreviewSide, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let (_, side, _) = read_source(&source)?;
    log::info!("source preview: records={}", side.records);
    Ok(side)
}

/// Most rows one page of the file detail returns.
const MAX_PAGE: usize = 200;

/// One page of a file read through a step's schema (WF-097).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRows {
    pub file_name: String,
    pub sheet: String,
    pub schema_name: String,
    pub schema_version: i64,
    pub columns: Vec<ColumnSpec>,
    /// Rows kept after the filter, before paging.
    pub total: usize,
    pub offset: usize,
    pub rows: Vec<source_table::TableRecord>,
    pub filtered_rows: usize,
    pub blank_rows: usize,
    pub issues: Vec<TableIssue>,
}

/// Reads the file a run step will read, through the step's schema (pinned
/// version, else the newest), and returns one page of its rows for display
/// in the run dialog (WF-097). Nothing is stored; logs carry counts only.
#[tauri::command]
pub fn read_source_rows(
    path: String,
    schema: String,
    schema_version: Option<i64>,
    offset: usize,
    limit: usize,
    query: Option<String>,
    state: State<'_, AppState>,
) -> Result<SourceRows, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let stored = {
        let database = lock_database(&state)?;
        definition_store::resolve_for_run(
            &database.conn,
            DefinitionKind::SourceSchema,
            &schema,
            schema_version,
            definition_store::RunMode::Trial,
        )
        .map_err(|error| store_error(&error))?
    };
    let source = PreviewSource {
        path,
        schema: stored.definition,
        group: None,
    };
    let (parsed, side, table) = read_source(&source)?;
    // The search box of the file's rows: only the rows it finds are paged.
    let needle = query
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_lowercase();
    let found: Vec<_> = table
        .records
        .into_iter()
        .filter(|record| record_matches(record, &needle))
        .collect();
    let total = found.len();
    let rows: Vec<_> = found
        .into_iter()
        .skip(offset)
        .take(limit.clamp(1, MAX_PAGE))
        .collect();
    log::info!(
        "source rows: total={total} offset={offset} page={}",
        rows.len()
    );
    Ok(SourceRows {
        file_name: side.file_name,
        sheet: side.sheet,
        schema_name: parsed.name.clone(),
        schema_version: stored.version,
        columns: parsed.effective_columns(),
        total,
        offset,
        rows,
        filtered_rows: table.filtered_rows,
        blank_rows: table.blank_rows,
        issues: side.issues,
    })
}

/// A row is found when one of its cells, as read from the sheet, contains
/// `needle` (already lower case); an empty needle finds every row.
fn record_matches(record: &source_table::TableRecord, needle: &str) -> bool {
    needle.is_empty()
        || record.cells.values().any(|cell| {
            cell.raw
                .as_deref()
                .is_some_and(|raw| raw.to_lowercase().contains(needle))
        })
}

fn parse<T: serde::de::DeserializeOwned>(
    definition: serde_json::Value,
    what: &str,
) -> Result<T, CommandError> {
    serde_json::from_value(definition).map_err(|_| CommandError {
        code: "DEFINITION_INVALID",
        message: format!("{what} không đúng định dạng."),
    })
}

/// A reconcile set, the left table's columns and the preview built from two
/// sample files.
fn build_reconcile(
    left: &PreviewSource,
    right: &PreviewSource,
    definition: serde_json::Value,
) -> Result<(ReconcileSet, Vec<ColumnSpec>, ReconcilePreview), CommandError> {
    let set: ReconcileSet = parse(definition, "Cấu hình đối soát")?;
    set.validate().map_err(invalid)?;
    let (left_side, left_columns, left_table) = read_table(left)?;
    let (right_side, right_columns, right_table) = read_table(right)?;
    set.check_columns(&left_columns, &right_columns)
        .map_err(invalid)?;
    let table = if left_table.is_usable() && right_table.is_usable() {
        let table = reconcile_tables::reconcile(
            &set,
            Side {
                columns: &left_columns,
                records: &left_table.records,
            },
            Side {
                columns: &right_columns,
                records: &right_table.records,
            },
        )
        .map_err(invalid)?;
        log::info!("reconcile preview: rows={}", table.rows.len());
        Some(table)
    } else {
        None
    };
    let preview = ReconcilePreview {
        left: left_side,
        right: right_side,
        table,
    };
    Ok((set, left_columns, preview))
}

/// Reads two sample files through their schemas and builds the
/// reconciliation table of a set being edited. Nothing is written; the
/// workbooks are not changed. Logs carry counts only.
#[tauri::command]
pub fn preview_reconcile(
    left: PreviewSource,
    right: PreviewSource,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<ReconcilePreview, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    build_reconcile(&left, &right, definition).map(|(_, _, preview)| preview)
}

/// The newest version of every criteria set (WF-075).
#[tauri::command]
pub fn list_criteria_sets(state: State<'_, AppState>) -> Result<Vec<DefinitionView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    list(&state, DefinitionKind::CriteriaSet)
}

/// WF-113 (CR-010 §6.4): the operators a criteria set may use, from the enums.
#[tauri::command]
pub fn list_operators(
    state: State<'_, AppState>,
) -> Result<Vec<audit_core::operators::OperatorInfo>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    Ok(audit_core::operators::catalog())
}

/// Saves a criteria set as a new draft version.
#[tauri::command]
pub fn save_criteria_set(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::ConfigCriteriaEdit)?;
    save(
        &state,
        &actor,
        DefinitionKind::CriteriaSet,
        &key,
        &definition,
        reason.as_deref(),
    )
}

/// The columns a check can read on a reconcile set's table (Q-3), so the
/// editor offers them before any file is chosen.
#[tauri::command]
pub fn reconcile_table_columns(
    definition: serde_json::Value,
    left_schema: serde_json::Value,
    left_group: Option<TableGroup>,
    state: State<'_, AppState>,
) -> Result<Vec<ColumnSpec>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let set: ReconcileSet = parse(definition, "Cấu hình đối soát")?;
    let schema: SourceSchema = parse(left_schema, "Khai báo cột")?;
    let columns = schema.effective_columns();
    let columns = left_group.map_or(columns.clone(), |group| group.columns(&columns));
    Ok(set.table_columns(&columns))
}

/// What a check reads in a preview: a file, or the reconciliation table of
/// two files (read-only, Q-3).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CheckInput {
    File {
        source: PreviewSource,
    },
    Reconcile {
        left: PreviewSource,
        right: PreviewSource,
        set: serde_json::Value,
    },
}

/// One checked record with a label to show: its row, its group or its key.
#[derive(Debug, Serialize)]
pub struct CheckRow {
    pub label: String,
    #[serde(flatten)]
    pub result: RecordResult,
    /// WF-093: the file, sheet and source rows of the record on each file
    /// read (on a reconciliation table: the key's rows on both sides).
    pub sources: Vec<EditorSourceView>,
    /// WF-110: name of the table row the record was taken by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<String>,
}

fn side_source(side: &PreviewSide, rows: Vec<u32>) -> EditorSourceView {
    EditorSourceView {
        file_name: side.file_name.clone(),
        sheet: side.sheet.clone(),
        rows,
    }
}

/// A check run on sample files, not stored (WF-075). `results` is `None`
/// when a file has a blocking issue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckPreview {
    pub sides: Vec<PreviewSide>,
    pub results: Option<Vec<CheckRow>>,
    /// WF-105 / WF-110: the rules a table compiles into (names and messages
    /// of the rule ids in `results`); empty for any other set.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    /// WF-110 (CR-010 §5.4): table rows that are never used; saving is
    /// still allowed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

fn prefix_rules(set: &CriteriaSet, columns: &[ColumnSpec]) -> Vec<Rule> {
    if matches!(
        set.combination,
        Combination::PrefixTable { .. }
            | Combination::DecisionTable { .. }
            | Combination::Conditional { .. }
    ) {
        set.compiled(columns).rules().to_vec()
    } else {
        Vec::new()
    }
}

/// Runs a criteria set being edited on sample files. Nothing is written;
/// the workbooks are not changed. Logs carry counts only.
#[tauri::command]
pub fn preview_criteria(
    input: CheckInput,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<CheckPreview, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let set: CriteriaSet = parse(definition, "Bộ tiêu chí")?;
    set.validate().map_err(invalid)?;
    let (sides, results, rules) = match input {
        CheckInput::File { source } => {
            let (side, columns, table) = read_table(&source)?;
            set.check_columns(&columns).map_err(invalid)?;
            let group_by = source
                .group
                .as_ref()
                .map(|g| g.by.clone())
                .unwrap_or_default();
            let results = if table.is_usable() {
                let rows: Vec<CheckRow> = criteria::evaluate(&set, &columns, &table.records)
                    .map_err(invalid)?
                    .into_iter()
                    .zip(&table.records)
                    .map(|(result, record)| CheckRow {
                        label: user_steps::record_label(
                            &result,
                            (!group_by.is_empty())
                                .then(|| source_table::group_of(record, &group_by))
                                .flatten()
                                .as_deref(),
                        ),
                        sources: vec![side_source(&side, result.rows.clone())],
                        applied: set.applied_row(&result).map(|row| row.name.clone()),
                        result,
                    })
                    .collect();
                Some(rows)
            } else {
                None
            };
            (vec![side], results, prefix_rules(&set, &columns))
        }
        CheckInput::Reconcile {
            left,
            right,
            set: reconcile_set,
        } => {
            let (reconcile_set, left_columns, preview) =
                build_reconcile(&left, &right, reconcile_set)?;
            let columns = reconcile_set.table_columns(&left_columns);
            set.check_columns(&columns).map_err(invalid)?;
            let results = match &preview.table {
                Some(table) => {
                    let records = table.as_records(&reconcile_set);
                    let rows: Vec<CheckRow> = criteria::evaluate(&set, &columns, &records)
                        .map_err(invalid)?
                        .into_iter()
                        .map(|result| {
                            // A record's rows are positions in the reconciliation table.
                            let keyed: Vec<_> = result
                                .rows
                                .iter()
                                .filter_map(|row| table.rows.get((*row as usize).saturating_sub(1)))
                                .collect();
                            let label = keyed
                                .first()
                                .map(|row| row.key.join(" · "))
                                .unwrap_or_default();
                            let sources = vec![
                                side_source(
                                    &preview.left,
                                    keyed.iter().flat_map(|r| r.left_rows.clone()).collect(),
                                ),
                                side_source(
                                    &preview.right,
                                    keyed.iter().flat_map(|r| r.right_rows.clone()).collect(),
                                ),
                            ];
                            CheckRow {
                                label,
                                applied: set.applied_row(&result).map(|row| row.name.clone()),
                                result,
                                sources,
                            }
                        })
                        .collect();
                    Some(rows)
                }
                None => None,
            };
            let rules = prefix_rules(&set, &columns);
            (vec![preview.left, preview.right], results, rules)
        }
    };
    if let Some(rows) = &results {
        log::info!("criteria preview: records={}", rows.len());
    }
    Ok(CheckPreview {
        sides,
        results,
        rules,
        warnings: set.warnings().into_iter().map(|w| w.message).collect(),
    })
}

#[cfg(test)]
mod search_tests {
    use super::record_matches;
    use import_engine::source_table::{CellValue, TableCell, TableRecord};

    fn record(raw: &[Option<&str>]) -> TableRecord {
        TableRecord {
            row: 2,
            cells: raw
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let cell = TableCell {
                        raw: r.map(str::to_owned),
                        value: CellValue::Missing,
                        column: "A".to_owned(),
                        row: None,
                    };
                    (format!("c{i}"), cell)
                })
                .collect(),
            group_rows: Vec::new(),
        }
    }

    #[test]
    fn a_row_is_found_by_part_of_a_cell_ignoring_case() {
        let row = record(&[Some("HD300381"), None, Some("Áo SALE")]);
        assert!(record_matches(&row, ""));
        assert!(record_matches(&row, "hd3003"));
        assert!(record_matches(&row, "sale"));
        assert!(!record_matches(&row, "quần"));
    }
}
