//! WF-003: versioned source profiles replace the hard-coded column mapping.
//!
//! The default profiles must read the `KiotViet` exports exactly as before,
//! and a changed export layout must be caught instead of silently misread.

use calamine::{Cell, Data, Range};

use import_engine::daily_summary;
use import_engine::invoice_detail;
use import_engine::profile::{DailyField, DailyProfile, InvoiceProfile, column_index};
use import_engine::validation::{IssueCode, Severity, ValidationReport};

const DAILY_FILE: &str = "BAO CAO CUOI NGAY 3.12.26.xls";
const INVOICE_FILE: &str = "HOA DON NGAY 3.12.26.xlsx";

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    Cell::new((row, col), Data::String(value.to_string()))
}

fn int(row: u32, col: u32, value: i64) -> Cell<Data> {
    Cell::new((row, col), Data::Int(value))
}

/// Header block of the real export: labels on rows 9–10 sit next to (not
/// always above) their data columns because of merged cells.
fn daily_header(shift: u32) -> Vec<Cell<Data>> {
    let s = |col: u32| if col >= 2 { col + shift } else { col };
    vec![
        text(4, 1, "Ngày bán:  03/12/2026"),
        text(8, s(15), "Doanh thu"),
        text(8, s(19), "Phí trả hàng"),
        text(9, 1, "Mã chứng từ"),
        text(9, s(2), "Khách hàng"),
        text(9, s(3), "Nhân viên"),
        text(9, s(6), "Thời gian"),
        text(9, s(9), "SL"),
        text(9, s(11), "Tổng tiền hàng"),
        text(9, s(13), "Giảm giá"),
        text(9, s(16), "Thu khác"),
        text(9, s(17), "VAT"),
        text(9, s(18), "Làm tròn"),
        text(9, s(20), "Thực thu"),
        text(9, s(22), "Ghi nợ"),
    ]
}

/// One invoice detail row with amounts in the real columns, moved right by
/// `shift` columns after column B.
fn daily_row(shift: u32) -> Vec<Cell<Data>> {
    vec![
        text(11, 1, "HD300227"),
        int(11, 10 + shift, 3),
        int(11, 12 + shift, 367_000),
        int(11, 13 + shift, 0),
        int(11, 15 + shift, 367_000),
        int(11, 16 + shift, 25_000),
        int(11, 20 + shift, 0),
        int(11, 21 + shift, 392_000),
    ]
}

fn daily_range(shift: u32) -> Range<Data> {
    let mut cells = daily_header(shift);
    cells.extend(daily_row(shift));
    Range::from_sparse(cells).unwrap()
}

fn errors(report: &ValidationReport, code: IssueCode) -> Vec<String> {
    report
        .issues
        .iter()
        .filter(|issue| issue.code == code && issue.severity == Severity::Error)
        .map(|issue| issue.message.clone())
        .collect()
}

fn shifted(profile: &DailyProfile, shift: u32) -> DailyProfile {
    let move_letter = |letter: &str| {
        let col = column_index(letter).unwrap();
        import_engine::validation::excel_column(if col >= 2 { col + shift } else { col })
    };
    let mut profile = profile.clone();
    for column in &mut profile.columns {
        column.column = move_letter(&column.column);
        if let Some(header) = &mut column.header {
            header.column = move_letter(&header.column);
        }
    }
    profile
}

#[test]
fn column_letters_round_trip() {
    assert_eq!(column_index("A"), Some(0));
    assert_eq!(column_index("m"), Some(12));
    assert_eq!(column_index("AA"), Some(26));
    assert_eq!(column_index(""), None);
    assert_eq!(column_index("A1"), None);
    assert_eq!(column_index("XFE"), None, "past the last Excel column");
}

#[test]
fn the_default_daily_profile_is_the_verified_kiotviet_layout() {
    let profile = DailyProfile::default();
    let column = |field: DailyField| {
        profile
            .columns
            .iter()
            .filter(|column| column.field == field)
            .map(|column| column.column.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(profile.code_column, "B");
    assert_eq!(column(DailyField::Gross), ["M"]);
    assert_eq!(column(DailyField::Discount), ["N"]);
    assert_eq!(column(DailyField::NetRevenue), ["P"]);
    assert_eq!(column(DailyField::OtherIncome), ["Q"]);
    assert_eq!(column(DailyField::Paid), ["U"]);
    assert_eq!(column(DailyField::Debt), ["V"]);
    assert_eq!(column(DailyField::QuantityDetail), ["K"]);
    assert_eq!(column(DailyField::QuantityAggregate), ["H", "I"]);
    assert!(profile.validate().is_ok());
}

#[test]
fn profiles_survive_a_json_round_trip() {
    let daily = DailyProfile::default();
    let json = serde_json::to_value(&daily).unwrap();
    assert_eq!(serde_json::from_value::<DailyProfile>(json).unwrap(), daily);

    let invoice = InvoiceProfile::default();
    let json = serde_json::to_value(&invoice).unwrap();
    assert_eq!(
        serde_json::from_value::<InvoiceProfile>(json).unwrap(),
        invoice
    );
}

#[test]
fn a_broken_daily_profile_is_refused_with_every_reason() {
    let mut profile = DailyProfile {
        code_column: "1B".to_string(),
        ..DailyProfile::default()
    };
    profile
        .columns
        .retain(|column| column.field != DailyField::Paid);
    let gross = profile
        .columns
        .iter()
        .find(|column| column.field == DailyField::Gross)
        .unwrap()
        .clone();
    profile.columns.push(gross);
    for column in &mut profile.columns {
        if column.field == DailyField::Discount {
            column.column = "P".to_string();
        }
    }

    let codes: Vec<&str> = profile
        .validate()
        .unwrap_err()
        .iter()
        .map(|error| error.code)
        .collect();
    assert!(codes.contains(&"PROFILE_COLUMN_INVALID"), "{codes:?}");
    assert!(codes.contains(&"PROFILE_FIELD_MISSING"), "{codes:?}");
    assert!(codes.contains(&"PROFILE_FIELD_DUPLICATE"), "{codes:?}");
    assert!(codes.contains(&"PROFILE_COLUMN_CONFLICT"), "{codes:?}");
}

#[test]
fn the_real_layout_passes_the_header_check() {
    let layout = DailyProfile::default().validate().unwrap();
    let report = daily_summary::validate_range_with(&daily_range(0), "S", DAILY_FILE, &layout);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
}

#[test]
fn an_inserted_column_is_caught_instead_of_misread() {
    let layout = DailyProfile::default().validate().unwrap();
    let report = daily_summary::validate_range_with(&daily_range(1), "S", DAILY_FILE, &layout);

    assert!(!report.is_importable());
    let messages = errors(&report, IssueCode::ProfileHeaderMismatch);
    let gross = messages
        .iter()
        .find(|message| message.contains("Tổng tiền hàng"))
        .expect("gross column flagged");
    assert!(gross.contains("L10"), "names the expected cell: {gross}");
    assert!(
        gross.contains("hiện nằm ở cột M"),
        "says where the label is now: {gross}"
    );
}

#[test]
fn a_profile_that_follows_the_new_layout_reads_the_same_amounts() {
    let before = daily_summary::parse_range_with(
        &daily_range(0),
        "S",
        &DailyProfile::default().validate().unwrap(),
    )
    .unwrap();

    let moved = shifted(&DailyProfile::default(), 1).validate().unwrap();
    let report = daily_summary::validate_range_with(&daily_range(1), "S", DAILY_FILE, &moved);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let after = daily_summary::parse_range_with(&daily_range(1), "S", &moved).unwrap();

    assert_eq!(after.len(), 1);
    assert_eq!(after[0].gross_amount, Some(367_000));
    assert_eq!(after[0].other_income_amount, Some(25_000));
    assert_eq!(after[0].debt_amount, Some(392_000));
    assert_eq!(after[0].quantity.as_deref(), Some("3"));
    assert_eq!(after, before);
}

// ---------------------------------------------------------------------------
// Invoice detail: mapped by header label
// ---------------------------------------------------------------------------

fn invoice_range(code_header: &str, gross_header: &str) -> Range<Data> {
    let headers = [
        code_header,
        "Thời gian",
        "Tên hàng",
        "Số lượng",
        gross_header,
        "Khách đã trả",
    ];
    let mut cells: Vec<Cell<Data>> = headers
        .iter()
        .enumerate()
        .map(|(col, header)| text(0, u32::try_from(col).unwrap(), header))
        .collect();
    cells.push(text(1, 0, "HD1"));
    cells.push(Cell::new(
        (1, 1),
        Data::String("03/12/2026 09:15:00".into()),
    ));
    cells.push(text(1, 2, "Áo thun"));
    cells.push(int(1, 3, 1));
    cells.push(int(1, 4, 120_000));
    cells.push(int(1, 5, 120_000));
    Range::from_sparse(cells).unwrap()
}

#[test]
fn the_default_invoice_profile_reads_the_standard_headers() {
    let layout = InvoiceProfile::default().validate().unwrap();
    let range = invoice_range("Mã hóa đơn", "Tổng tiền hàng");
    let report = invoice_detail::validate_range_with(&range, "S", INVOICE_FILE, &layout);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let invoices = invoice_detail::parse_range_with(&range, "S", &layout).unwrap();
    assert_eq!(invoices[0].gross_amount, Some(120_000));
}

#[test]
fn renamed_headers_can_be_mapped_by_the_user() {
    let range = invoice_range("Mã HĐ", "Tổng tiền hàng (VND)");

    let default = InvoiceProfile::default().validate().unwrap();
    let report = invoice_detail::validate_range_with(&range, "S", INVOICE_FILE, &default);
    assert!(!report.is_importable());

    let mut profile = InvoiceProfile::default();
    profile.set("invoice_code", "Mã HĐ");
    profile.set("gross_amount", "Tổng tiền hàng (VND)");
    let layout = profile.validate().unwrap();
    let report = invoice_detail::validate_range_with(&range, "S", INVOICE_FILE, &layout);
    assert!(report.issues.is_empty(), "{:?}", report.issues);

    let invoices = invoice_detail::parse_range_with(&range, "S", &layout).unwrap();
    assert_eq!(invoices[0].invoice_code, "HD1");
    assert_eq!(invoices[0].gross_amount, Some(120_000));
}

#[test]
fn a_missing_mapped_column_names_the_label_the_user_chose() {
    let mut profile = InvoiceProfile::default();
    profile.set("product_name", "Tên sản phẩm");
    let layout = profile.validate().unwrap();
    let report = invoice_detail::validate_range_with(
        &invoice_range("Mã hóa đơn", "Tổng tiền hàng"),
        "S",
        INVOICE_FILE,
        &layout,
    );
    let missing = errors(&report, IssueCode::ColumnMissing);
    assert_eq!(missing.len(), 1);
    assert!(missing[0].contains("Tên sản phẩm"), "{}", missing[0]);
}

#[test]
fn an_invoice_profile_needs_its_required_fields_and_distinct_labels() {
    let mut profile = InvoiceProfile::default();
    profile.set("quantity", "  ");
    profile.set("paid_amount", "Tổng tiền hàng");
    let codes: Vec<&str> = profile
        .validate()
        .unwrap_err()
        .iter()
        .map(|error| error.code)
        .collect();
    assert!(codes.contains(&"PROFILE_FIELD_MISSING"), "{codes:?}");
    assert!(codes.contains(&"PROFILE_LABEL_DUPLICATE"), "{codes:?}");

    let mut unknown = InvoiceProfile::default();
    unknown.set("no_such_field", "X");
    let codes: Vec<&str> = unknown
        .validate()
        .unwrap_err()
        .iter()
        .map(|error| error.code)
        .collect();
    assert_eq!(codes, ["PROFILE_FIELD_UNKNOWN"]);
}

// ---------------------------------------------------------------------------
// Customer, staff and document time (RT01 needs them)
// ---------------------------------------------------------------------------

#[test]
fn the_default_profile_reads_customer_staff_and_document_time() {
    let profile = DailyProfile::default();
    let column = |field: DailyField| {
        profile
            .columns
            .iter()
            .find(|column| column.field == field)
            .map(|column| {
                (
                    column.column.clone(),
                    column.header.clone().map(|h| h.column),
                )
            })
    };
    assert_eq!(
        column(DailyField::Customer),
        Some(("C".into(), Some("C".into())))
    );
    assert_eq!(
        column(DailyField::Staff),
        Some(("D".into(), Some("D".into())))
    );
    // H holds the time on document rows and the quantity on subtotal rows.
    assert_eq!(
        column(DailyField::DocumentTime),
        Some(("H".into(), Some("G".into())))
    );
    assert!(profile.validate().is_ok());
    assert!(!DailyField::Customer.is_required());
}

#[test]
fn document_rows_carry_customer_staff_and_time_subtotals_do_not() {
    let mut cells = daily_header(0);
    cells.extend(daily_row(0));
    cells.push(text(11, 2, "Khách Mẫu"));
    cells.push(text(11, 3, "ONLINE (Mẫu)"));
    // 03/12/2026 11:57:00 as an Excel serial.
    cells.push(Cell::new((11, 7), Data::Float(46_359.497_916_666_67)));
    cells.push(text(12, 1, "Hóa đơn: 1"));
    cells.push(int(12, 7, 3));
    cells.push(text(12, 2, "không phải khách"));
    let range = Range::from_sparse(cells).unwrap();

    let layout = DailyProfile::default().validate().unwrap();
    let report = daily_summary::validate_range_with(&range, "S", DAILY_FILE, &layout);
    assert!(report.issues.is_empty(), "{:?}", report.issues);

    let rows = daily_summary::parse_range_with(&range, "S", &layout).unwrap();
    assert_eq!(rows[0].customer_name.as_deref(), Some("Khách Mẫu"));
    assert_eq!(rows[0].staff_name.as_deref(), Some("ONLINE (Mẫu)"));
    assert_eq!(
        rows[0].document_time.as_deref(),
        Some("2026-12-03T11:57:00.000+07:00")
    );
    assert_eq!(
        rows[1].customer_name, None,
        "subtotal rows have no customer"
    );
    assert_eq!(
        rows[1].document_time, None,
        "H is a quantity on subtotal rows"
    );
    assert_eq!(rows[1].quantity.as_deref(), Some("3"));
}

#[test]
fn only_document_time_may_share_its_column_with_the_subtotal_quantity() {
    let mut profile = DailyProfile::default();
    for column in &mut profile.columns {
        if column.field == DailyField::Customer {
            column.column = "H".to_string();
        }
    }
    let codes: Vec<&str> = profile
        .validate()
        .unwrap_err()
        .iter()
        .map(|error| error.code)
        .collect();
    // Customer on H collides with both the subtotal quantity and the time.
    assert_eq!(codes, ["PROFILE_COLUMN_CONFLICT"; 2]);
}
