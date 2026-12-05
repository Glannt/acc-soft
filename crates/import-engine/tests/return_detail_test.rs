//! WF-060 (first part): mapping of the `KiotViet` returns export. Standard
//! columns: the owner's `DanhSachChiTietTraHang` export of 05/12/2026.

use calamine::{Cell, Data, Range};

use import_engine::profile::{RETURN_FIELDS, RETURN_FIELDS_LEGACY, ReturnProfile};
use import_engine::return_detail::validate_range_with;
use import_engine::validation::{IssueCode, Severity};

const FILE: &str = "TRA HANG 3.12.26.xlsx";

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    Cell::new((row, col), Data::String(value.to_string()))
}

/// Every column of the standard export, one return.
fn range(skip: &[&str]) -> Range<Data> {
    let labels: Vec<&str> = RETURN_FIELDS
        .iter()
        .map(|spec| spec.label)
        .filter(|label| !skip.contains(label))
        .collect();
    let mut cells: Vec<Cell<Data>> = labels
        .iter()
        .enumerate()
        .map(|(col, label)| text(0, u32::try_from(col).unwrap(), label))
        .collect();
    for (col, label) in labels.iter().enumerate() {
        let col = u32::try_from(col).unwrap();
        let value = match *label {
            "Mã trả hàng" => text(1, col, "CHHD900001"),
            "Thời gian" => text(1, col, "03/12/2026 11:54:00"),
            "Tổng tiền hàng trả" | "Cần trả khách" => {
                Cell::new((1, col), Data::Int(367_000))
            }
            _ => continue,
        };
        cells.push(value);
    }
    Range::from_sparse(cells).unwrap()
}

#[test]
fn the_default_profile_lists_every_exported_column() {
    let profile = ReturnProfile::default();
    assert_eq!(profile.fields.len(), 40);
    assert_eq!(profile.fields["return_code"], "Mã trả hàng");
    assert_eq!(profile.fields["invoice_code"], "Mã hóa đơn");
    assert_eq!(profile.fields["payable_to_customer"], "Cần trả khách");
    // The return-level discount and the per-line discount are two columns.
    assert_eq!(profile.fields["discount_amount"], "Giảm giá phiếu trả");
    assert_eq!(profile.fields["unit_discount"], "Giảm giá");
    assert_eq!(profile.fields["gross_amount"], "Tổng tiền hàng trả");
    // Not in the standard export: known, not read by default.
    assert!(!profile.fields.contains_key("delivery_status"));
    let required: Vec<&str> = RETURN_FIELDS
        .iter()
        .filter(|spec| spec.required)
        .map(|spec| spec.key)
        .collect();
    assert_eq!(required, ["return_code", "return_time"]);
    assert!(profile.validate().is_ok());
}

#[test]
fn a_file_with_every_column_passes_the_header_check() {
    let layout = ReturnProfile::default().validate().unwrap();
    let report = validate_range_with(&range(&[]), "S", FILE, &layout);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(report.data_rows, 1);
    assert_eq!(report.file_date.as_deref(), Some("2026-12-03"));
}

#[test]
fn a_column_left_out_of_the_export_is_a_warning_a_required_one_an_error() {
    let layout = ReturnProfile::default().validate().unwrap();
    let report = validate_range_with(&range(&["Kênh bán", "Thời gian"]), "S", FILE, &layout);
    let found: Vec<(Severity, IssueCode, String)> = report
        .issues
        .iter()
        .map(|issue| {
            (
                issue.severity,
                issue.code,
                issue.column.clone().unwrap_or_default(),
            )
        })
        .collect();
    assert!(found.contains(&(
        Severity::Error,
        IssueCode::ColumnMissing,
        "Thời gian".into()
    )));
    assert!(found.contains(&(
        Severity::Warning,
        IssueCode::ColumnMissing,
        "Kênh bán".into()
    )));
    assert!(!report.is_importable());
}

#[test]
fn a_sheet_without_the_return_code_header_is_refused() {
    let layout = ReturnProfile::default().validate().unwrap();
    let report = validate_range_with(&range(&["Mã trả hàng"]), "S", FILE, &layout);
    assert_eq!(report.issues[0].code, IssueCode::HeaderMissing);
}

#[test]
fn a_renamed_column_is_mapped_by_the_user() {
    let mut profile = ReturnProfile::default();
    profile.set("return_code", "Mã phiếu trả");
    let range = {
        let mut cells = vec![text(0, 0, "Mã phiếu trả"), text(0, 1, "Thời gian")];
        cells.push(text(1, 0, "TH900001"));
        cells.push(text(1, 1, "03/12/2026 10:00:00"));
        Range::from_sparse(cells).unwrap()
    };
    let mut only_required = profile.clone();
    only_required
        .fields
        .retain(|key, _| key == "return_code" || key == "return_time");
    let report = validate_range_with(&range, "S", FILE, &only_required.validate().unwrap());
    assert!(report.issues.is_empty(), "{:?}", report.issues);
}

#[test]
fn a_saved_mapping_that_names_a_legacy_column_still_loads() {
    let mut profile = ReturnProfile::default();
    for spec in &RETURN_FIELDS_LEGACY {
        profile.set(spec.key, spec.label);
    }
    let layout = profile.validate().unwrap();
    let report = validate_range_with(&range(&[]), "S", FILE, &layout);
    let missing: Vec<String> = report
        .issues
        .iter()
        .filter(|issue| issue.code == IssueCode::ColumnMissing)
        .filter_map(|issue| issue.column.clone())
        .collect();
    assert_eq!(missing, ["Giảm thuế hoàn lại", "Trạng thái giao hàng"]);
    assert!(report.is_importable(), "only warnings");
}

#[test]
fn a_fractional_line_price_is_reported() {
    let layout = ReturnProfile::default().validate().unwrap();
    let mut range = range(&[]);
    let col = RETURN_FIELDS
        .iter()
        .position(|spec| spec.label == "Giá bán")
        .unwrap();
    range.set_value((1, u32::try_from(col).unwrap()), Data::Float(1_000.5));
    let report = validate_range_with(&range, "S", FILE, &layout);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == IssueCode::InvalidValue
                && issue.column.as_deref() == Some("Giá bán")),
        "{:?}",
        report.issues
    );
}
