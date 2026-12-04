use calamine::{Cell, Data, Range};

use import_engine::daily_summary::{DailySummaryRow, PaymentMethod, RecordType, parse_range};

const SHEET: &str = "EndOfDayDocumentLC";

fn cell(row: u32, col: u32, value: Data) -> Cell<Data> {
    Cell::new((row, col), value)
}

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    cell(row, col, Data::String(value.to_string()))
}

fn int(row: u32, col: u32, value: i64) -> Cell<Data> {
    cell(row, col, Data::Int(value))
}

/// Builds a compact, anonymized end-of-day report with the same column layout
/// as the real `KiotViet` export.
fn fixture() -> Range<Data> {
    let cells = vec![
        // Header block.
        text(1, 1, "Ngày lập: 04/12/2026 10:13"),
        text(4, 1, "Ngày bán:  03/12/2026"),
        text(5, 1, "Ngày thanh toán:  03/12/2026"),
        text(6, 1, "Chi nhánh: KHO HÀNG MẪU"),
        // Column header row that marks the start of the data block.
        text(9, 1, "Mã chứng từ"),
        // Invoice subtotal, with its discount wrapped onto the next row.
        text(11, 1, "Hóa đơn: 301"),
        int(11, 7, 969),
        int(11, 12, 314_791_050),
        int(11, 15, 313_163_300),
        int(11, 16, 1_672_302),
        int(11, 20, 253_106_250),
        int(11, 21, 61_729_352),
        int(12, 13, -1_627_750),
        // "Other" subtotal.
        text(13, 1, "Khác"),
        int(13, 8, 188),
        int(13, 12, 60_524_150),
        int(13, 13, -466_100),
        int(13, 15, 60_058_050),
        int(13, 21, 61_705_352),
        // Payment-method subtotals.
        text(76, 1, "TM"),
        int(76, 8, 529),
        int(76, 12, 171_133_850),
        text(77, 1, "CK"),
        int(77, 8, 6),
        int(77, 12, 5_754_000),
        text(78, 1, "Ví"),
        int(78, 8, 246),
        int(78, 12, 77_379_050),
        // Detail rows: invoice, return-by-document, return-by-product.
        text(79, 1, "HD300383"),
        int(79, 7, 46_359),
        int(79, 10, 1),
        int(79, 12, 499_000),
        int(79, 15, 499_000),
        int(79, 20, 499_000),
        text(80, 1, "CHHD300219"),
        int(80, 10, 2),
        int(80, 12, -354_000),
        text(81, 1, "TH008609"),
        int(81, 10, 1),
        int(81, 12, -469_000),
        // A row with no monetary values at all: missing must stay NULL.
        text(82, 1, "HD300001"),
        int(82, 10, 1),
    ];

    Range::from_sparse(cells).expect("fixture within cell limits")
}

fn rows() -> Vec<DailySummaryRow> {
    parse_range(&fixture(), SHEET).expect("fixture parses")
}

fn find<'a>(rows: &'a [DailySummaryRow], code: &str) -> &'a DailySummaryRow {
    rows.iter()
        .find(|row| row.document_code.as_deref() == Some(code))
        .unwrap_or_else(|| panic!("missing row {code}"))
}

#[test]
fn reads_the_header_block() {
    let all = rows();
    let first = &all[0];

    assert_eq!(first.report_date, "2026-12-03");
    assert_eq!(first.payment_date.as_deref(), Some("2026-12-03"));
    assert_eq!(
        first.generated_at.as_deref(),
        Some("2026-12-04T10:13:00.000+07:00")
    );
    assert_eq!(first.branch_name.as_deref(), Some("KHO HÀNG MẪU"));
}

#[test]
fn classifies_the_invoice_subtotal_and_merges_the_wrapped_discount() {
    let all = rows();
    let row = find(&all, "Hóa đơn: 301");

    assert_eq!(row.record_type, RecordType::Invoice);
    assert_eq!(row.payment_method, PaymentMethod::All);
    assert_eq!(row.document_count, Some(301));
    assert_eq!(row.quantity.as_deref(), Some("969"));
    assert_eq!(row.gross_amount, Some(314_791_050));
    assert_eq!(row.discount_amount, Some(-1_627_750));
    assert_eq!(row.net_revenue_amount, Some(313_163_300));
    assert_eq!(row.other_income_amount, Some(1_672_302));
    assert_eq!(row.paid_amount, Some(253_106_250));
    assert_eq!(row.debt_amount, Some(61_729_352));
    assert_eq!(row.source_row, 12);
}

#[test]
fn classifies_other_and_payment_method_subtotals() {
    let all = rows();

    let other = find(&all, "Khác");
    assert_eq!(other.record_type, RecordType::Other);
    assert_eq!(other.payment_method, PaymentMethod::Other);
    assert_eq!(other.quantity.as_deref(), Some("188"));

    let cash = find(&all, "TM");
    assert_eq!(cash.record_type, RecordType::PaymentMethod);
    assert_eq!(cash.payment_method, PaymentMethod::Cash);
    assert_eq!(cash.quantity.as_deref(), Some("529"));

    assert_eq!(find(&all, "CK").payment_method, PaymentMethod::Transfer);
    assert_eq!(find(&all, "Ví").payment_method, PaymentMethod::Wallet);
}

#[test]
fn classifies_detail_rows_from_their_document_code() {
    let all = rows();

    let invoice = find(&all, "HD300383");
    assert_eq!(invoice.record_type, RecordType::Invoice);
    assert_eq!(invoice.payment_method, PaymentMethod::All);
    assert_eq!(invoice.quantity.as_deref(), Some("1"));
    assert_eq!(invoice.gross_amount, Some(499_000));

    assert_eq!(find(&all, "CHHD300219").record_type, RecordType::Return);
    assert_eq!(find(&all, "TH008609").record_type, RecordType::Return);
}

#[test]
fn missing_amounts_stay_null_instead_of_zero() {
    let all = rows();
    let row = find(&all, "HD300001");

    assert_eq!(row.gross_amount, None);
    assert_eq!(row.discount_amount, None);
    assert_eq!(row.net_revenue_amount, None);
    assert_eq!(row.other_income_amount, None);
    assert_eq!(row.vat_amount, None);
    assert_eq!(row.rounding_amount, None);
    assert_eq!(row.return_fee_amount, None);
    assert_eq!(row.paid_amount, None);
    assert_eq!(row.debt_amount, None);
    assert_eq!(row.quantity.as_deref(), Some("1"));
}
