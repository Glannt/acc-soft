//! Tables built in memory, for tests of one step.

use std::collections::BTreeMap;

use audit_core::user_steps::{DefRef, FileRef, UserTable};
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use serde_json::json;

pub fn column(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
    }
}

/// `at` is `HH:MM:SS` on 03/12, or `4 HH:MM:SS` on 04/12.
pub fn at(text: &str) -> CellValue {
    let (day, time) = text.split_once(' ').unwrap_or(("3", text));
    CellValue::DateTime(format!("2026-12-0{day}T{time}").parse().unwrap())
}

pub fn text(value: &str) -> CellValue {
    if value.is_empty() {
        CellValue::Missing
    } else {
        CellValue::Text(value.into())
    }
}

pub fn table(name: &str, columns: &[(&str, ColumnType)], rows: &[Vec<CellValue>]) -> UserTable {
    let columns: Vec<ColumnSpec> = columns.iter().map(|(k, t)| column(k, *t)).collect();
    let schema: SourceSchema = serde_json::from_value(json!({
        "name": name, "code": name,
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": columns,
    }))
    .unwrap();
    let records = rows
        .iter()
        .enumerate()
        .map(|(i, cells)| TableRecord {
            row: u32::try_from(i + 2).unwrap().into(),
            cells: columns
                .iter()
                .zip(cells)
                .map(|(c, value)| {
                    let cell = TableCell {
                        raw: match value {
                            CellValue::Missing => None,
                            CellValue::Text(t) => Some(t.clone()),
                            // What an invalid cell says is still there.
                            other => Some(format!("{other:?}")),
                        },
                        value: value.clone(),
                        column: "A".into(),
                        row: None,
                    };
                    (c.key.clone(), cell)
                })
                .collect::<BTreeMap<_, _>>(),
            group_rows: Vec::new(),
            parts: Vec::new(),
        })
        .collect();
    UserTable {
        files: vec![FileRef {
            file_name: format!("{name}.xlsx"),
            sha256: name.repeat(64).chars().take(64).collect(),
            sheet: "Sheet1".into(),
            schema: DefRef {
                key: name.into(),
                version: 1,
                sha256: "s".repeat(64),
            },
        }],
        schema,
        columns,
        table: SourceTable {
            sheet: "Sheet1".into(),
            header_row: Some(1),
            records,
            blank_rows: 0,
            filtered_rows: 0,
            issues: Vec::new(),
        },
        group_by: Vec::new(),
        parts: Vec::new(),
    }
}
