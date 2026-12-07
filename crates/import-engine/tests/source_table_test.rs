//! WF-072: user-defined source schemas and the generic table reader
//! (CR-002, ADR-012 §1). Synthetic cells only.

use calamine::{Data, Range};
use import_engine::source_schema::{
    ColumnGroup, ColumnSpec, ColumnType, Layout, MAX_COLUMN_GROUPS, MAX_GROUP_COLUMNS, RowFilter,
    SheetSelector, SourceSchema, column_index,
};
use import_engine::source_table::{CellValue, read_table};
use import_engine::workbook::read_sheet;
use serde_json::json;

fn by_label(key: &str, label: &str, data_type: ColumnType, required: bool) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(label.into()),
        letter: None,
        data_type,
        required,
        group_value: false,
    }
}

fn by_letter(key: &str, letter: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: None,
        letter: Some(letter.into()),
        data_type,
        required: false,
        group_value: false,
    }
}

fn schema(layout: Layout, columns: Vec<ColumnSpec>) -> SourceSchema {
    SourceSchema {
        name: "Hóa đơn chi tiết".into(),
        code: "HDCT".into(),
        sheet: SheetSelector::First,
        layout,
        row_filter: None,
        columns,
        group_key: Vec::new(),
        computed_columns: Vec::new(),
        column_groups: Vec::new(),
    }
}

fn codes(schema: &SourceSchema) -> Vec<&'static str> {
    schema
        .validate()
        .err()
        .unwrap_or_default()
        .iter()
        .map(|p| p.code)
        .collect()
}

fn sheet(rows: &[&[Data]]) -> Range<Data> {
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let mut range = Range::new(
        (0, 0),
        (
            u32::try_from(rows.len() - 1).unwrap(),
            u32::try_from(width - 1).unwrap(),
        ),
    );
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            range.set_value(
                (u32::try_from(r).unwrap(), u32::try_from(c).unwrap()),
                value.clone(),
            );
        }
    }
    range
}

fn s(text: &str) -> Data {
    Data::String(text.into())
}

#[test]
fn a_schema_is_stored_as_plain_json() {
    let mut header = schema(
        Layout::Header { header_row: None },
        vec![by_label(
            "invoice_code",
            "Mã hóa đơn",
            ColumnType::Code,
            true,
        )],
    );
    header.row_filter = Some(RowFilter::PrefixIn {
        column: "invoice_code".into(),
        prefixes: vec!["HD".into()],
    });
    let value = serde_json::to_value(&header).unwrap();
    assert_eq!(
        value["layout"],
        json!({ "kind": "HEADER", "header_row": null })
    );
    assert_eq!(value["columns"][0]["type"], "CODE");
    assert_eq!(value["row_filter"]["kind"], "PREFIX_IN");
    let back: SourceSchema = serde_json::from_value(value).unwrap();
    assert_eq!(back, header);
}

fn column_group(name: &str, columns: &[&str]) -> ColumnGroup {
    ColumnGroup {
        name: name.into(),
        columns: columns.iter().map(|c| (*c).to_string()).collect(),
    }
}

/// WF-090 (CR-004 §4.5, D-5): named column groups.
#[test]
fn column_groups_are_checked_with_stable_codes() {
    let with = |groups: Vec<ColumnGroup>| {
        let mut s = schema(
            Layout::Header { header_row: None },
            vec![
                by_label("discount", "Giảm giá", ColumnType::Money, false),
                by_label("discount_pct", "Giảm giá %", ColumnType::Percent, false),
            ],
        );
        s.column_groups = groups;
        codes(&s)
    };
    assert_eq!(
        with(vec![column_group(
            "Giảm giá sản phẩm",
            &["discount", "discount_pct"]
        )]),
        Vec::<&str>::new()
    );
    let cases: [(Vec<ColumnGroup>, &[&str]); 7] = [
        (
            vec![column_group("Nhóm", &["discount", "nope"])],
            &["SCHEMA_COLUMN_GROUP_COLUMN_UNKNOWN"],
        ),
        (
            vec![
                column_group("Giảm giá", &["discount"]),
                column_group(" giảm  GIÁ ", &["discount_pct"]),
            ],
            &["SCHEMA_COLUMN_GROUP_NAME_DUPLICATE"],
        ),
        (
            vec![column_group("  ", &["discount"])],
            &["SCHEMA_COLUMN_GROUP_NAME_INVALID"],
        ),
        (
            vec![column_group("Discount", &["discount_pct"])],
            &["SCHEMA_COLUMN_GROUP_NAME_CLASHES_KEY"],
        ),
        (
            vec![column_group("Nhóm", &[])],
            &["SCHEMA_COLUMN_GROUP_EMPTY"],
        ),
        (
            vec![column_group("Nhóm", &["discount", "discount"])],
            &["SCHEMA_COLUMN_GROUP_COLUMN_DUPLICATE"],
        ),
        (
            (0..=MAX_COLUMN_GROUPS)
                .map(|n| column_group(&format!("Nhóm {n}"), &["discount"]))
                .collect(),
            &["SCHEMA_COLUMN_GROUPS_TOO_MANY"],
        ),
    ];
    for (groups, expected) in cases {
        assert_eq!(with(groups), expected);
    }
    let big: Vec<String> = (0..=MAX_GROUP_COLUMNS).map(|n| format!("c{n}")).collect();
    let big: Vec<&str> = big.iter().map(String::as_str).collect();
    assert!(with(vec![column_group("Nhóm", &big)]).contains(&"SCHEMA_COLUMN_GROUP_TOO_LARGE"));
    // A group over the preset's fixed columns.
    let mut preset = schema(Layout::KiotvietDailyReport, vec![]);
    preset.column_groups = vec![column_group("Thu", &["paid_amount", "debt_amount"])];
    assert!(preset.validate().is_ok());
}

#[test]
fn a_schema_saved_before_wf090_reads_and_saves_as_before() {
    let old = json!({
        "name": "Hóa đơn chi tiết",
        "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "discount", "label": "Giảm giá", "type": "MONEY", "required": false, "group_value": false }
        ],
        "group_key": []
    });
    let parsed: SourceSchema = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(parsed.column_groups, []);
    // Re-serialised without the new field: the stored SHA-256 does not change.
    assert_eq!(serde_json::to_value(&parsed).unwrap(), old);
}

#[test]
fn every_schema_problem_has_a_stable_code() {
    let mut bad = schema(
        Layout::Header {
            header_row: Some(0),
        },
        vec![
            by_label("Invoice", "Mã", ColumnType::Code, true),
            by_label("amount", "Tiền", ColumnType::Money, false),
            by_label("amount", "  ", ColumnType::Money, false),
        ],
    );
    bad.code = "hd ct".into();
    bad.group_key = vec!["nope".into()];
    bad.row_filter = Some(RowFilter::PrefixIn {
        column: "missing".into(),
        prefixes: Vec::new(),
    });
    let found = codes(&bad);
    for code in [
        "SCHEMA_CODE_INVALID",
        "SCHEMA_ROW_INVALID",
        "SCHEMA_COLUMN_KEY_INVALID",
        "SCHEMA_COLUMN_KEY_DUPLICATE",
        "SCHEMA_COLUMN_LABEL_MISSING",
        "SCHEMA_GROUP_KEY_UNKNOWN",
        "SCHEMA_FILTER_COLUMN_UNKNOWN",
        "SCHEMA_FILTER_PREFIXES_INVALID",
    ] {
        assert!(found.contains(&code), "{code} in {found:?}");
    }

    let mut position = schema(
        Layout::Position { first_data_row: 2 },
        vec![
            by_letter("code", "B", ColumnType::Code),
            by_letter("other", "B", ColumnType::Text),
            by_letter("bad", "b1", ColumnType::Text),
        ],
    );
    position.columns[0].group_value = true;
    let found = codes(&position);
    assert!(
        found.contains(&"SCHEMA_COLUMN_PLACE_DUPLICATE"),
        "{found:?}"
    );
    assert!(found.contains(&"SCHEMA_COLUMN_LETTER_INVALID"), "{found:?}");
    assert!(
        found.contains(&"SCHEMA_GROUP_VALUE_WITHOUT_GROUP"),
        "{found:?}"
    );

    let mut preset = schema(Layout::KiotvietDailyReport, vec![]);
    assert!(preset.validate().is_ok());
    preset
        .columns
        .push(by_letter("code", "B", ColumnType::Code));
    assert_eq!(codes(&preset), ["SCHEMA_PRESET_COLUMNS"]);
    assert_eq!(
        codes(&schema(Layout::Header { header_row: None }, vec![])),
        ["SCHEMA_NO_COLUMNS"]
    );
}

#[test]
fn column_letters() {
    assert_eq!(column_index("A"), Some(0));
    assert_eq!(column_index("H"), Some(7));
    assert_eq!(column_index("AA"), Some(26));
    assert_eq!(column_index("XFD"), Some(16_383));
    assert_eq!(column_index("XFE"), None);
    assert_eq!(column_index("a"), None);
}

#[test]
fn header_columns_are_found_by_label_and_typed_strictly() {
    let range = sheet(&[
        &[s("Danh sách hóa đơn")],
        &[
            s("Ghi chú"),
            s("mã  HÓA ĐƠN"),
            s("Khách cần trả"),
            s("Số lượng"),
        ],
        &[Data::Empty, s("HD1"), Data::Int(500_000), s("1.5")],
        &[Data::Empty, Data::Empty, Data::Empty, Data::Empty],
        &[Data::Empty, s("HD2"), Data::Float(1_000.5), s("abc")],
        &[Data::Empty, s("HD3"), s("12a"), Data::Float(2.0)],
    ]);
    let schema = schema(
        Layout::Header { header_row: None },
        vec![
            by_label("invoice_code", "Mã hóa đơn", ColumnType::Code, true),
            by_label("payable", "Khách cần trả", ColumnType::Money, false),
            by_label("quantity", "Số lượng", ColumnType::Quantity, false),
            by_label("note", "Không có cột này", ColumnType::Text, false),
        ],
    );
    let table = read_table(&range, "S", &schema);
    assert!(table.is_usable(), "{:?}", table.issues);
    assert_eq!(table.header_row, Some(2));
    assert_eq!(table.blank_rows, 1);
    let rows: Vec<u32> = table.records.iter().map(|r| r.row).collect();
    assert_eq!(rows, [3, 5, 6]);
    let value = |i: usize, key: &str| table.records[i].cells[key].value.clone();
    assert_eq!(value(0, "payable"), CellValue::Money(500_000));
    assert_eq!(value(0, "quantity"), CellValue::Decimal("1.5".into()));
    assert_eq!(table.records[0].cells["payable"].column, "C");
    // Never zero or blank: a value that does not fit is invalid.
    assert_eq!(value(1, "payable"), CellValue::Invalid("MONEY_NOT_WHOLE"));
    assert_eq!(value(1, "quantity"), CellValue::Invalid("NOT_A_DECIMAL"));
    assert_eq!(
        value(2, "payable"),
        CellValue::Invalid("MONEY_NOT_A_NUMBER")
    );
    assert_eq!(value(2, "quantity"), CellValue::Decimal("2".into()));
    assert_eq!(value(0, "note"), CellValue::Missing);

    let codes: Vec<(&str, bool, Vec<u32>)> = table
        .issues
        .iter()
        .map(|i| (i.code, i.blocking, i.rows.clone()))
        .collect();
    assert!(
        codes.contains(&("COLUMN_MISSING", false, vec![])),
        "{codes:?}"
    );
    assert!(
        codes.contains(&("MONEY_NOT_WHOLE", false, vec![5])),
        "{codes:?}"
    );
    assert!(
        codes.contains(&("MONEY_NOT_A_NUMBER", false, vec![6])),
        "{codes:?}"
    );
    // Issues never carry cell values.
    assert!(
        table.issues.iter().all(|i| !i.message.contains("HD")),
        "{:?}",
        table.issues
    );
}

#[test]
fn a_missing_required_column_makes_the_table_unusable() {
    let range = sheet(&[&[s("Tên hàng")], &[s("Áo")]]);
    let table = read_table(
        &range,
        "S",
        &schema(
            Layout::Header {
                header_row: Some(1),
            },
            vec![by_label(
                "invoice_code",
                "Mã hóa đơn",
                ColumnType::Code,
                true,
            )],
        ),
    );
    assert!(!table.is_usable());
    assert_eq!(table.issues[0].code, "COLUMN_MISSING");
    assert_eq!(table.records.len(), 0);

    let search = read_table(
        &range,
        "S",
        &schema(
            Layout::Header { header_row: None },
            vec![by_label(
                "invoice_code",
                "Mã hóa đơn",
                ColumnType::Code,
                true,
            )],
        ),
    );
    assert_eq!(search.issues[0].code, "HEADER_NOT_FOUND");
}

#[test]
fn position_columns_with_a_row_filter_count_what_they_leave_out() {
    let range = sheet(&[
        &[s("BÁO CÁO"), Data::Empty, Data::Empty],
        &[Data::Empty, s("HD1"), Data::Int(100)],
        &[Data::Empty, s("Tổng"), Data::Int(300)],
        &[Data::Empty, s("chhd2"), Data::Int(-100)],
        &[Data::Empty, s("TH3"), Data::Int(-50)],
    ]);
    let mut position = schema(
        Layout::Position { first_data_row: 2 },
        vec![
            by_letter("code", "B", ColumnType::Code),
            by_letter("amount", "C", ColumnType::Money),
        ],
    );
    position.row_filter = Some(RowFilter::PrefixIn {
        column: "code".into(),
        prefixes: vec!["HD".into(), "CHHD".into()],
    });
    let table = read_table(&range, "S", &position);
    let kept: Vec<(u32, CellValue)> = table
        .records
        .iter()
        .map(|r| (r.row, r.cells["amount"].value.clone()))
        .collect();
    assert_eq!(
        kept,
        [(2, CellValue::Money(100)), (4, CellValue::Money(-100))]
    );
    assert_eq!(table.filtered_rows, 2);
    assert_eq!(table.header_row, None);
    // WF-088: the positions of the rows left out, as many as the count, no values.
    let filtered = table
        .issues
        .iter()
        .find(|i| i.code == "ROW_FILTERED")
        .expect("reported");
    assert_eq!(filtered.rows, vec![3, 5]);
    assert_eq!(filtered.rows.len(), table.filtered_rows);
    assert!(!filtered.blocking);
    assert_eq!(filtered.column.as_deref(), Some("code"));
    assert!(!filtered.message.contains("Tổng") && !filtered.message.contains("TH3"));
    assert!(table.is_usable());
}

#[test]
fn has_value_filter_lists_the_header_rows_it_leaves_out() {
    let range = sheet(&[
        &[s("Mã"), s("Tiền")],
        &[s("HD1"), Data::Int(100)],
        &[Data::Empty, Data::Int(300)],
        &[s("HD2"), Data::Int(50)],
        &[Data::Empty, Data::Int(7)],
    ]);
    let mut header = schema(
        Layout::Header { header_row: None },
        vec![
            by_label("code", "Mã", ColumnType::Code, false),
            by_label("amount", "Tiền", ColumnType::Money, false),
        ],
    );
    header.row_filter = Some(RowFilter::HasValue {
        column: "code".into(),
    });
    let table = read_table(&range, "S", &header);
    assert_eq!(
        table.records.iter().map(|r| r.row).collect::<Vec<_>>(),
        [2, 4]
    );
    let filtered = table
        .issues
        .iter()
        .find(|i| i.code == "ROW_FILTERED")
        .expect("reported");
    assert_eq!(filtered.rows, vec![3, 5]);
    assert_eq!(table.filtered_rows, filtered.rows.len());
}

#[test]
fn a_schema_without_a_filter_is_unchanged() {
    use sha2::{Digest, Sha256};
    let range = sheet(&[
        &[s("Mã"), s("Tiền")],
        &[s("HD1"), Data::Int(100)],
        &[Data::Empty, Data::Int(300)],
    ]);
    let plain = schema(
        Layout::Header { header_row: None },
        vec![
            by_label("code", "Mã", ColumnType::Code, false),
            by_label("amount", "Tiền", ColumnType::Money, false),
        ],
    );
    // The stored text (and so its SHA-256) has no filter key, as before WF-088.
    let text = serde_json::to_value(&plain).unwrap().to_string();
    assert!(!text.contains("row_filter"));
    let back: SourceSchema = serde_json::from_str(&text).unwrap();
    let again = serde_json::to_value(&back).unwrap().to_string();
    assert_eq!(Sha256::digest(&text), Sha256::digest(&again));
    let table = read_table(&range, "S", &plain);
    assert_eq!(table.records.len(), 2);
    assert_eq!(table.filtered_rows, 0);
    assert!(table.issues.iter().all(|i| i.code != "ROW_FILTERED"));
    assert_eq!(table, read_table(&range, "S", &back));
}

#[test]
fn a_group_value_that_differs_inside_a_group_is_reported() {
    let range = sheet(&[
        &[s("Mã hóa đơn"), s("Giảm giá hóa đơn")],
        &[s("HD1"), Data::Int(10_000)],
        &[s("HD1"), Data::Int(10_000)],
        &[s("HD2"), Data::Int(5_000)],
        &[s("hd2"), Data::Int(0)],
        &[Data::Empty, Data::Int(1)],
    ]);
    let mut grouped = schema(
        Layout::Header { header_row: None },
        vec![
            by_label("invoice_code", "Mã hóa đơn", ColumnType::Code, false),
            by_label(
                "invoice_discount",
                "Giảm giá hóa đơn",
                ColumnType::Money,
                false,
            ),
        ],
    );
    grouped.columns[1].group_value = true;
    grouped.group_key = vec!["invoice_code".into()];
    assert!(grouped.validate().is_ok());
    let table = read_table(&range, "S", &grouped);
    let issues: Vec<(&str, Vec<u32>)> = table
        .issues
        .iter()
        .map(|i| (i.code, i.rows.clone()))
        .collect();
    assert_eq!(
        issues,
        [
            ("GROUP_KEY_MISSING", vec![6]),
            ("GROUP_VALUE_MISMATCH", vec![4, 5])
        ]
    );
}

#[test]
fn a_named_sheet_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("two-sheets.xlsx");
    let mut workbook = rust_xlsxwriter::Workbook::new();
    workbook
        .add_worksheet()
        .set_name("Tổng")
        .unwrap()
        .write_string(0, 0, "x")
        .unwrap();
    workbook
        .add_worksheet()
        .set_name("Chi tiết")
        .unwrap()
        .write_string(0, 0, "Mã hóa đơn")
        .unwrap();
    workbook.save(&path).unwrap();

    let (name, range) = read_sheet(
        &path,
        &SheetSelector::Named {
            name: "Chi tiết".into(),
        },
    )
    .unwrap();
    assert_eq!(name, "Chi tiết");
    assert_eq!(
        range.get_value((0, 0)),
        Some(&Data::String("Mã hóa đơn".into()))
    );
    assert_eq!(read_sheet(&path, &SheetSelector::First).unwrap().0, "Tổng");
    assert!(
        read_sheet(
            &path,
            &SheetSelector::Named {
                name: "Không có".into()
            }
        )
        .is_err()
    );
}

#[test]
fn hostile_cells_stay_inert_text_or_invalid() {
    let columns = vec![
        by_label("code", "Mã", ColumnType::Code, true),
        by_label("amount", "Tiền", ColumnType::Money, false),
        by_label("qty", "SL", ColumnType::Quantity, false),
    ];
    let huge = "A".repeat(100_000);
    let range = sheet(&[
        &[s("Mã"), s("Tiền"), s("SL")],
        &[s("=HYPERLINK(\"x\")"), s("=1+1"), s("+5")],
        &[s(&huge), Data::Float(f64::NAN), Data::Float(f64::INFINITY)],
        &[s("HD3"), Data::Float(1e300), s("1e5")],
    ]);
    let table = read_table(
        &range,
        "Sheet1",
        &schema(Layout::Header { header_row: None }, columns),
    );
    assert_eq!(table.records.len(), 3);
    let cell = |row: usize, key: &str| table.records[row].cells[key].value.clone();

    // A formula-looking text is kept as text, never evaluated.
    assert_eq!(cell(0, "code"), CellValue::Text("=HYPERLINK(\"x\")".into()));
    assert_eq!(cell(0, "amount"), CellValue::Invalid("MONEY_NOT_A_NUMBER"));
    assert_eq!(cell(0, "qty"), CellValue::Invalid("NOT_A_DECIMAL"));
    // A very large cell is read without loss or panic.
    assert_eq!(cell(1, "code"), CellValue::Text(huge.clone()));
    assert_eq!(cell(1, "amount"), CellValue::Invalid("MONEY_NOT_WHOLE"));
    assert_eq!(cell(1, "qty"), CellValue::Invalid("NOT_A_DECIMAL"));
    // Out-of-range money and exponent text are invalid, never coerced.
    assert_eq!(cell(2, "amount"), CellValue::Invalid("MONEY_NOT_WHOLE"));
    assert_eq!(cell(2, "qty"), CellValue::Invalid("NOT_A_DECIMAL"));
    // Issues never carry cell values.
    let messages: String = table.issues.iter().map(|i| i.message.as_str()).collect();
    assert!(!messages.contains("HYPERLINK") && !messages.contains(&huge[..50]));
}

#[test]
fn a_broken_or_missing_file_is_an_error_not_an_empty_table() {
    let dir = std::env::temp_dir().join(format!("wf072-broken-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = dir.join("broken.xlsx");
    std::fs::write(&broken, b"PK\x03\x04 not really a workbook").unwrap();
    assert!(read_sheet(&broken, &SheetSelector::First).is_err());
    assert!(read_sheet(&dir.join("missing.xlsx"), &SheetSelector::First).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
