//! User-defined definitions for the canvas (CR-002): Excel file schemas
//! ("Tệp Excel", WF-073) and reconcile sets ("Đối soát", WF-077), saved as
//! versioned drafts in the definition store. Approval and activation come
//! with WF-079. Definitions hold column labels and settings typed by the
//! user, never cell values.

use std::path::PathBuf;

use audit_core::criteria::{self, Combination, CriteriaSet, RecordResult, Rule};
use audit_core::definition_store::{self, DefinitionError, DefinitionKind, StoredDefinition};
use audit_core::order_table;
use audit_core::reconcile_tables::{self, ReconcileSet, ReconcileTable, Side};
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
    /// Excel file schemas with a group column: the order table's columns (WF-089).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_columns: Option<Vec<ColumnSpec>>,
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
        order_columns: None,
    }
}

fn with_columns(mut view: DefinitionView) -> DefinitionView {
    if let Ok(schema) = serde_json::from_value::<SourceSchema>(view.definition.clone()) {
        view.columns = Some(schema.effective_columns());
        view.order_columns = Some(schema.order_columns()).filter(|c| !c.is_empty());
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

/// Saves a new draft version and returns it. The same content as the
/// newest version saves nothing and returns that one.
fn save(
    state: &State<'_, AppState>,
    kind: DefinitionKind,
    key: &str,
    definition: &serde_json::Value,
    reason: Option<&str>,
) -> Result<DefinitionView, CommandError> {
    let key = key.trim();
    let mut database = lock_database(state)?;
    let version =
        match definition_store::save_draft(&mut database.conn, kind, key, definition, reason) {
            Ok(version) | Err(DefinitionError::Unchanged { version }) => version,
            Err(error) => return Err(store_error(&error)),
        };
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
pub fn inspect_workbook_columns(path: String) -> Result<WorkbookColumnsView, CommandError> {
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
    save(
        &state,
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
    save(
        &state,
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
pub fn preview_source_table(source: PreviewSource) -> Result<PreviewSide, CommandError> {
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
    state: State<'_, AppState>,
) -> Result<SourceRows, CommandError> {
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
    };
    let (parsed, side, table) = read_source(&source)?;
    let total = table.records.len();
    let rows: Vec<_> = table
        .records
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
    let (left_schema, left_side, left_table) = read_source(left)?;
    let (right_schema, right_side, right_table) = read_source(right)?;
    // WF-089: the line or order table of each file, as the set says.
    let (left_columns, left_table) = order_table::select(&left_schema, &left_table, set.left_table)
        .map_err(|e| invalid(vec![e]))?;
    let (right_columns, right_table) =
        order_table::select(&right_schema, &right_table, set.right_table)
            .map_err(|e| invalid(vec![e]))?;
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
) -> Result<ReconcilePreview, CommandError> {
    build_reconcile(&left, &right, definition).map(|(_, _, preview)| preview)
}

/// The newest version of every criteria set (WF-075).
#[tauri::command]
pub fn list_criteria_sets(state: State<'_, AppState>) -> Result<Vec<DefinitionView>, CommandError> {
    list(&state, DefinitionKind::CriteriaSet)
}

/// WF-113 (CR-010 §6.4): the operators a criteria set may use, from the enums.
#[tauri::command]
#[must_use]
pub fn list_operators() -> Vec<audit_core::operators::OperatorInfo> {
    audit_core::operators::catalog()
}

/// WF-111 (CR-010 §7): a WF-105 prefix table as the decision table it means
/// (same results); any other set as it is. `columns` name the columns in the
/// finding text, as the old table did.
#[tauri::command]
pub fn criteria_as_table(
    definition: serde_json::Value,
    columns: Vec<ColumnSpec>,
) -> Result<serde_json::Value, CommandError> {
    let set: CriteriaSet = parse(definition, "Bộ tiêu chí")?;
    let table = set.prefix_as_table(&columns).unwrap_or(set);
    serde_json::to_value(table).map_err(|_| CommandError {
        code: "DEFINITION_INVALID",
        message: "Bộ tiêu chí không đúng định dạng.".into(),
    })
}

/// WF-111 (CR-010 §5.4): what may be wrong but does not block saving (rows a
/// higher-priority row always takes first).
#[tauri::command]
pub fn criteria_warnings(definition: serde_json::Value) -> Result<Vec<String>, CommandError> {
    let set: CriteriaSet = parse(definition, "Bộ tiêu chí")?;
    Ok(set.warnings().into_iter().map(|w| w.message).collect())
}

/// Saves a criteria set as a new draft version.
#[tauri::command]
pub fn save_criteria_set(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    save(
        &state,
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
) -> Result<Vec<ColumnSpec>, CommandError> {
    let set: ReconcileSet = parse(definition, "Cấu hình đối soát")?;
    let schema: SourceSchema = parse(left_schema, "Khai báo cột")?;
    Ok(set.table_columns(&schema.columns_for(set.left_table.unwrap_or_default())))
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

fn file_label(result: &RecordResult) -> String {
    result.group.as_ref().map_or_else(
        || format!("Dòng {}", result.rows.first().copied().unwrap_or(0)),
        |group| group.join(" · "),
    )
}

/// Runs a criteria set being edited on sample files. Nothing is written;
/// the workbooks are not changed. Logs carry counts only.
#[tauri::command]
pub fn preview_criteria(
    input: CheckInput,
    definition: serde_json::Value,
) -> Result<CheckPreview, CommandError> {
    let set: CriteriaSet = parse(definition, "Bộ tiêu chí")?;
    set.validate().map_err(invalid)?;
    let (sides, results, rules) = match input {
        CheckInput::File { source } => {
            let (schema, side, lines) = read_source(&source)?;
            let (columns, table) =
                order_table::select(&schema, &lines, set.table).map_err(|e| invalid(vec![e]))?;
            set.check_columns(&columns, &schema.column_groups)
                .map_err(invalid)?;
            let results = if table.is_usable() {
                let rows: Vec<CheckRow> =
                    criteria::evaluate(&set, &columns, &schema.column_groups, &table.records)
                        .map_err(invalid)?
                        .into_iter()
                        .map(|result| CheckRow {
                            label: file_label(&result),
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
            set.check_columns(&columns, &[]).map_err(invalid)?;
            let results = match &preview.table {
                Some(table) => {
                    let records = table.as_records(&reconcile_set);
                    let rows: Vec<CheckRow> = criteria::evaluate(&set, &columns, &[], &records)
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
