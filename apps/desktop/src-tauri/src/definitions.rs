//! User-defined definitions for the canvas (CR-002): Excel file schemas
//! ("Tệp Excel", WF-073) and reconcile sets ("Đối soát", WF-077), saved as
//! versioned drafts in the definition store. Approval and activation come
//! with WF-079. Definitions hold column labels and settings typed by the
//! user, never cell values.

use std::path::{Path, PathBuf};

use audit_core::criteria::{
    self, Classification, Combination, CriteriaSet, Placed, RecordResult, Rule,
};
use audit_core::definition_store::{
    self, DefinitionError, DefinitionKind, DefinitionStatus, StoredDefinition,
};
use audit_core::reconcile_tables::{self, ReconcileSet, ReconcileTable, Side};
use audit_core::user_steps::{self, TableGroup};
use import_engine::persist::file_name_of;
use import_engine::source_schema::{ColumnSpec, SourceSchema};
use import_engine::source_table::{self, SourceRow, TableIssue};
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
    /// CR-038: Excel file schemas only: the tables the file gives (one for
    /// declared columns), each with its columns; `columns` are the first's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<SchemaTableView>>,
}

/// CR-038: whether `key` is the table a step names, or, when it names none,
/// the "Chứng từ" table (`main` for declared columns), as the run reads it.
fn is_wanted(key: &str, wanted: Option<&str>) -> bool {
    use import_engine::source_schema::{DOCUMENTS_TABLE, MAIN_TABLE};
    wanted.map_or(key == DOCUMENTS_TABLE || key == MAIN_TABLE, |w| key == w)
}

/// CR-038: one table a schema reads.
#[derive(Debug, Serialize)]
pub struct SchemaTableView {
    pub key: String,
    pub name: String,
    pub columns: Vec<ColumnSpec>,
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
        tables: None,
    }
}

fn with_columns(mut view: DefinitionView) -> DefinitionView {
    if let Ok(schema) = serde_json::from_value::<SourceSchema>(view.definition.clone()) {
        view.columns = Some(schema.effective_columns());
        view.tables = Some(
            schema
                .tables()
                .into_iter()
                .map(|t| SchemaTableView {
                    key: t.key,
                    name: t.name,
                    columns: t.columns,
                })
                .collect(),
        );
    }
    view
}

/// CR-041: the configurations a logged run read, as they were, by kind.
#[derive(Debug, Default, Serialize)]
pub struct RunDefinitionsView {
    pub schemas: Vec<DefinitionView>,
    pub sets: Vec<DefinitionView>,
    pub criteria: Vec<DefinitionView>,
    pub classifications: Vec<DefinitionView>,
}

pub(crate) fn run_definitions(stored: Vec<StoredDefinition>) -> RunDefinitionsView {
    let mut views = RunDefinitionsView::default();
    for item in stored {
        match item.kind {
            DefinitionKind::SourceSchema => views.schemas.push(with_columns(view(item))),
            DefinitionKind::ReconcileSet => views.sets.push(view(item)),
            DefinitionKind::CriteriaSet => views.criteria.push(view(item)),
            DefinitionKind::Classification => views.classifications.push(view(item)),
            DefinitionKind::Criterion => {}
        }
    }
    views
}

pub(crate) fn store_error(error: &DefinitionError) -> CommandError {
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
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::WorkflowEdit,
        |conn, actor| {
            definition_store::is_owner_or_new(conn, DefinitionKind::SourceSchema, key.trim(), actor)
        },
    )?;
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
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::ConfigReconcileEdit,
        |conn, actor| {
            definition_store::is_owner_or_new(conn, DefinitionKind::ReconcileSet, key.trim(), actor)
        },
    )?;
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
    /// CR-038: which table of the file; `None` = its first.
    #[serde(default)]
    pub table: Option<String>,
}

/// How a sample file was read.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSide {
    pub file_name: String,
    pub sheet: String,
    pub records: usize,
    pub issues: Vec<TableIssue>,
    /// CR-038: every table of the file with its row count.
    pub tables: Vec<PreviewTableCount>,
}

/// CR-038: a table of a sample file and how many rows it has.
#[derive(Debug, Serialize)]
pub struct PreviewTableCount {
    pub key: String,
    pub name: String,
    pub records: usize,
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
    let (_, side, columns, table) = read_source(source)?;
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
) -> Result<
    (
        SourceSchema,
        PreviewSide,
        Vec<ColumnSpec>,
        source_table::SourceTable,
    ),
    CommandError,
> {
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
    let tables = source_table::read_tables(&range, &sheet, &schema);
    let counts = tables
        .iter()
        .map(|t| PreviewTableCount {
            key: t.key.clone(),
            name: t.name.clone(),
            records: t.table.records.len(),
        })
        .collect();
    let first_issues: Vec<TableIssue> = tables
        .first()
        .map(|t| t.table.issues.clone())
        .unwrap_or_default();
    let wanted = source.table.as_deref().filter(|key| !key.is_empty());
    let picked = tables
        .into_iter()
        .find(|t| is_wanted(&t.key, wanted))
        .ok_or_else(|| CommandError {
            code: "TABLE_UNKNOWN",
            message: "Tệp không có bảng đã chọn.".to_string(),
        })?;
    // Notes about rows of no table ride on the first table: keep them.
    let mut issues = picked.table.issues.clone();
    for issue in first_issues {
        if !issues.contains(&issue) {
            issues.push(issue);
        }
    }
    let side = PreviewSide {
        file_name,
        sheet,
        records: picked.table.records.len(),
        issues,
        tables: counts,
    };
    Ok((schema, side, picked.columns, picked.table))
}

/// Reads one sample file through a schema, not stored: record count and
/// issues (WF-087: e.g. end-of-day rows left out). Carries no cell values.
#[tauri::command]
pub fn preview_source_table(
    source: PreviewSource,
    state: State<'_, AppState>,
) -> Result<PreviewSide, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let (_, side, _, _) = read_source(&source)?;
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
    /// CR-038: every table of the file with its row count.
    pub tables: Vec<PreviewTableCount>,
}

/// Reads the file a run step will read, through the step's schema (pinned
/// version, else the newest), and returns one page of its rows for display
/// in the run dialog (WF-097). Nothing is stored; logs carry counts only.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // one per IPC argument
pub fn read_source_rows(
    path: String,
    schema: String,
    schema_version: Option<i64>,
    offset: usize,
    limit: usize,
    query: Option<String>,
    table: Option<String>,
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
        table,
    };
    let (parsed, side, columns, table) = read_source(&source)?;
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
        columns,
        total,
        offset,
        rows,
        filtered_rows: table.filtered_rows,
        blank_rows: table.blank_rows,
        issues: side.issues,
        tables: side.tables,
    })
}

/// The lines of a file with the given rows.
#[derive(Debug, Serialize)]
pub struct CardLines {
    pub columns: Vec<ColumnSpec>,
    pub rows: Vec<source_table::TableRecord>,
}

/// CR-044 §6 "Thẻ đơn": the lines `rows` of a file a run read, through the
/// same declaration. Refused when the file is no longer the one read: its row
/// numbers would point at other lines. Logs carry counts only.
#[tauri::command]
pub fn read_card_lines(
    path: String,
    sha256: String,
    schema: String,
    schema_version: i64,
    rows: Vec<u32>,
    state: State<'_, AppState>,
) -> Result<CardLines, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let stored = {
        let database = lock_database(&state)?;
        definition_store::load(
            &database.conn,
            DefinitionKind::SourceSchema,
            &schema,
            schema_version,
        )
        .map_err(|error| store_error(&error))?
    };
    let now = import_engine::persist::file_sha256(Path::new(&path)).map_err(|_| CommandError {
        code: "FILE_UNREADABLE",
        message: "Không đọc được tệp đã dùng khi chạy.".to_string(),
    })?;
    if now != sha256 {
        return Err(CommandError {
            code: "SOURCE_FILE_CHANGED",
            message: "Tệp đã thay đổi sau khi chạy. Chạy lại để xem đúng dòng.".to_string(),
        });
    }
    let mut source = PreviewSource {
        path,
        schema: stored.definition,
        group: None,
        table: None,
    };
    let (_, side, columns, table) = read_source(&source)?;
    let mut found = card_lines(columns, table, &rows);
    // CR-038: a report has several tables; a row is in one of them.
    for other in side.tables.iter().skip(1) {
        if !found.rows.is_empty() {
            break;
        }
        source.table = Some(other.key.clone());
        let (_, _, columns, table) = read_source(&source)?;
        found = card_lines(columns, table, &rows);
    }
    log::info!("card lines: rows={}", found.rows.len());
    Ok(found)
}

fn card_lines(
    columns: Vec<ColumnSpec>,
    table: source_table::SourceTable,
    rows: &[u32],
) -> CardLines {
    let mut lines = table.records;
    lines.retain(|record| rows.contains(&record.row.row));
    CardLines {
        columns,
        rows: lines,
    }
}

/// A row is found when one of its cells, as read from the sheet, contains
/// `needle` (already lower case); an empty needle finds every row.
fn record_matches(record: &source_table::TableRecord, needle: &str) -> bool {
    needle.is_empty() || record.contains(needle)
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

/// CR-038: the end-of-day preset's tables as the schema dialog offers them:
/// every column of the documents table and of a total table, and the
/// default tables.
#[derive(Debug, Serialize)]
pub struct ReportTableCatalog {
    pub documents: Vec<ColumnSpec>,
    pub totals: Vec<ColumnSpec>,
    pub defaults: Vec<import_engine::source_schema::TableSpec>,
    /// Payment-method labels read when a schema lists none.
    pub payment_methods: Vec<&'static str>,
}

/// CR-038: what the schema dialog needs to show the preset's tables.
#[tauri::command]
pub fn report_table_catalog(
    state: State<'_, AppState>,
) -> Result<ReportTableCatalog, CommandError> {
    use import_engine::source_schema::{
        DAILY_REPORT_COLUMNS, DAILY_TOTAL_COLUMNS, default_daily_tables,
    };
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let specs = |fixed: &[(&str, &str, import_engine::source_schema::ColumnType)]| {
        fixed
            .iter()
            .map(|(key, label, data_type)| ColumnSpec {
                key: (*key).to_string(),
                label: Some((*label).to_string()),
                letter: None,
                data_type: *data_type,
                required: false,
            })
            .collect()
    };
    Ok(ReportTableCatalog {
        documents: specs(&DAILY_REPORT_COLUMNS),
        totals: specs(&DAILY_TOTAL_COLUMNS),
        defaults: default_daily_tables(),
        payment_methods: import_engine::source_schema::DEFAULT_PAYMENT_METHODS.to_vec(),
    })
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
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::ConfigCriteriaEdit,
        |conn, actor| {
            definition_store::is_owner_or_new(conn, DefinitionKind::CriteriaSet, key.trim(), actor)
        },
    )?;
    save(
        &state,
        &actor,
        DefinitionKind::CriteriaSet,
        &key,
        &definition,
        reason.as_deref(),
    )
}

/// CR-044 §5: the conditions of every "Phân loại" step.
#[tauri::command]
pub fn list_classifications(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    list(&state, DefinitionKind::Classification)
}

/// Saves the conditions of a "Phân loại" step under a new key, or returns
/// those of `based_on` when nothing changed. Nothing is overwritten, so an
/// account that may make workflows may make these.
#[tauri::command]
pub fn save_classification(
    based_on: Option<String>,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::ConfigCriteriaEdit,
        |_, _| Ok(true),
    )?;
    let mut database = lock_database(&state)?;
    let (key, version) = definition_store::save_classification(
        &mut database.conn,
        &actor,
        based_on.as_deref(),
        &definition,
    )
    .map_err(|error| store_error(&error))?;
    log::info!("classification saved: key={key} version={version}");
    definition_store::load(
        &database.conn,
        DefinitionKind::Classification,
        &key,
        version,
    )
    .map(view)
    .map_err(|error| store_error(&error))
}

/// How many records of a sample file go where: `classes` in the order of the
/// classification.
#[derive(Debug, Default, Serialize)]
pub struct ClassCounts {
    pub classes: Vec<usize>,
    pub unclassified: usize,
    pub insufficient: usize,
}

/// A classification tried on a sample file, not stored. `counts` is `None`
/// when the file has a blocking issue.
#[derive(Debug, Serialize)]
pub struct ClassificationPreview {
    pub side: PreviewSide,
    pub counts: Option<ClassCounts>,
}

/// Tries a classification being edited on a sample file. Nothing is written;
/// logs carry counts only.
#[tauri::command]
pub fn preview_classification(
    source: PreviewSource,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<ClassificationPreview, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let classification: Classification = parse(definition, "Phân loại")?;
    let (side, columns, table) = read_table(&source)?;
    let placed = classification
        .place(&columns, &table.records)
        .map_err(invalid)?;
    let counts = table.is_usable().then(|| {
        let mut counts = ClassCounts {
            classes: vec![0; classification.classes.len()],
            ..ClassCounts::default()
        };
        for place in &placed {
            *match place {
                Placed::Class(index) => &mut counts.classes[*index],
                Placed::Unclassified => &mut counts.unclassified,
                Placed::Insufficient => &mut counts.insufficient,
            } += 1;
        }
        counts
    });
    log::info!("classification preview: records={}", placed.len());
    Ok(ClassificationPreview { side, counts })
}

/// The columns a check can read on a reconcile set's table (Q-3), so the
/// editor offers them before any file is chosen. `left_columns` are those of
/// the table that reaches the step's left input.
#[tauri::command]
pub fn reconcile_table_columns(
    definition: serde_json::Value,
    left_columns: Vec<ColumnSpec>,
    state: State<'_, AppState>,
) -> Result<Vec<ColumnSpec>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let set: ReconcileSet = parse(definition, "Cấu hình đối soát")?;
    Ok(set.table_columns(&left_columns))
}

/// What a check reads in a preview: a file, or the reconciliation table of
/// two files (read-only, Q-3).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
#[allow(clippy::large_enum_variant)] // read once per preview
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

fn side_source(side: &PreviewSide, rows: &[SourceRow]) -> EditorSourceView {
    EditorSourceView {
        file_name: side.file_name.clone(),
        sheet: side.sheet.clone(),
        // A preview reads one file a side.
        rows: rows.iter().map(|r| r.row).collect(),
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
                            user_steps::line_code(&columns, record),
                        ),
                        sources: vec![side_source(&side, &result.rows)],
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
                                .filter_map(|row| {
                                    table.rows.get((row.row as usize).saturating_sub(1))
                                })
                                .collect();
                            let label = keyed
                                .first()
                                .map(|row| row.key.join(" · "))
                                .unwrap_or_default();
                            let sources = vec![
                                side_source(
                                    &preview.left,
                                    &keyed
                                        .iter()
                                        .flat_map(|r| r.left_rows.clone())
                                        .collect::<Vec<_>>(),
                                ),
                                side_source(
                                    &preview.right,
                                    &keyed
                                        .iter()
                                        .flat_map(|r| r.right_rows.clone())
                                        .collect::<Vec<_>>(),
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
            row: 2.into(),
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
            parts: Vec::new(),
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

/// CR-033: the shared criteria library, newest version of each.
#[tauri::command]
pub fn list_criteria_library(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    // Q-33.2: a deleted (archived) criterion leaves the library.
    Ok(list(&state, DefinitionKind::Criterion)?
        .into_iter()
        .filter(|v| v.status != DefinitionStatus::Archived.as_str())
        .collect())
}

/// CR-033 (Q-33.2): the criteria sets copying library criterion `key` and
/// the workflows reading them, for the warnings on edit and delete.
#[tauri::command]
pub fn criterion_usage(
    key: String,
    state: State<'_, AppState>,
) -> Result<Vec<audit_core::workflow_store::CriterionUse>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let database = lock_database(&state)?;
    audit_core::workflow_store::criterion_usage(&database.conn, key.trim()).map_err(|error| {
        CommandError {
            code: error.code(),
            message: error.to_string(),
        }
    })
}

/// CR-033 (Q-33.2): "Xóa" a library criterion (archived, never deleted).
#[tauri::command]
pub fn archive_library_criterion(
    key: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::ConfigCriteriaEdit)?;
    let mut database = lock_database(&state)?;
    definition_store::archive_library_criterion(&mut database.conn, &actor, key.trim())
        .map_err(|error| store_error(&error))?;
    log::info!("library criterion archived: key={}", key.trim());
    Ok(())
}

/// What saving a library criterion did.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySaveView {
    pub saved: DefinitionView,
    /// Criteria sets whose copy was rewritten.
    pub updated: Vec<String>,
    /// Criteria sets left as they were, with why (one line each).
    pub refused: Vec<String>,
}

/// CR-033: saves a library criterion and rewrites its copy in every criteria
/// set that uses it.
#[tauri::command]
pub fn save_library_criterion(
    key: String,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<LibrarySaveView, CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::ConfigCriteriaEdit)?;
    let key = key.trim();
    let mut database = lock_database(&state)?;
    let done = definition_store::save_library_criterion(
        &mut database.conn,
        &actor,
        key,
        &definition,
        None,
    )
    .map_err(|error| store_error(&error))?;
    log::info!(
        "library criterion saved: key={key} version={} sets_updated={} sets_refused={}",
        done.version,
        done.updated.len(),
        done.refused.len()
    );
    let saved =
        definition_store::load(&database.conn, DefinitionKind::Criterion, key, done.version)
            .map(view)
            .map_err(|error| store_error(&error))?;
    Ok(LibrarySaveView {
        saved,
        updated: done.updated,
        refused: done
            .refused
            .into_iter()
            .map(|(set, problems)| {
                let first = problems
                    .first()
                    .map(|p| p.message.clone())
                    .unwrap_or_default();
                format!("{set}: {first}")
            })
            .collect(),
    })
}
