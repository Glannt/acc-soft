use calamine::{Cell, Data, ExcelDateTime, ExcelDateTimeType, Range};

use import_engine::invoice_detail::{InvoiceRecord, PaymentMethod, parse_range};

const SHEET: &str = "DanhSachChiTietHoaDon_KV0412202";

const HEADERS: [&str; 35] = [
    "Mã hóa đơn",
    "Thời gian",
    "Thời gian tạo",
    "Ngày cập nhật",
    "Mã trả hàng",
    "Mã khách hàng",
    "Tên khách hàng",
    "Điện thoại",
    "Bảng giá",
    "Người bán",
    "Người tạo",
    "Ghi chú",
    "Tổng tiền hàng",
    "Giảm giá hóa đơn",
    "Thu khác",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Thẻ",
    "Ví",
    "Chuyển khoản",
    "Trạng thái",
    "Nhóm hàng",
    "Mã hàng",
    "Mã vạch",
    "Tên hàng",
    "Thương hiệu",
    "ĐVT",
    "Ghi chú hàng hóa",
    "Số lượng",
    "Đơn giá",
    "Giảm giá %",
    "Giảm giá",
    "Giá bán",
    "Thành tiền",
];

fn datetime(row: u32, col: u32, serial: f64) -> Cell<Data> {
    let value = ExcelDateTime::new(serial, ExcelDateTimeType::DateTime, false);
    Cell::new((row, col), Data::DateTime(value))
}

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    Cell::new((row, col), Data::String(value.to_string()))
}

fn int(row: u32, col: u32, value: i64) -> Cell<Data> {
    Cell::new((row, col), Data::Int(value))
}

fn customer_headers() -> Vec<Cell<Data>> {
    HEADERS
        .iter()
        .enumerate()
        .map(|(col, header)| text(0, u32::try_from(col).expect("column fits u32"), header))
        .collect()
}

/// Row 1 of the fixture: one invoice line, paid fully by cash.
fn first_line() -> Vec<Cell<Data>> {
    vec![
        text(1, 0, "HD300383"),
        datetime(1, 1, 46_359.823_944_409_72),
        datetime(1, 2, 46_359.823_944_409_72),
        text(1, 3, ""),
        text(1, 4, ""),
        text(1, 5, "KH0001"),
        text(1, 6, "KHÁCH MẪU"),
        text(1, 7, "0000000000"),
        text(1, 8, "Bảng giá chung"),
        text(1, 9, "NHÂN VIÊN MẪU"),
        text(1, 10, "SHOPEE"),
        text(1, 11, ""),
        int(1, 12, 499_000),
        int(1, 13, 0),
        int(1, 14, 0),
        int(1, 15, 499_000),
        int(1, 16, 499_000),
        int(1, 17, 499_000),
        int(1, 18, 0),
        int(1, 19, 0),
        int(1, 20, 0),
        text(1, 21, "Hoàn thành"),
        text(1, 22, "Nhóm A"),
        text(1, 23, "SP0001"),
        text(1, 24, "8930000000001"),
        text(1, 25, "Sản phẩm mẫu"),
        text(1, 26, "Thương hiệu mẫu"),
        text(1, 27, "Hộp"),
        text(1, 28, ""),
        int(1, 29, 2),
        int(1, 30, 579_000),
        int(1, 31, 5),
        int(1, 32, 28_950),
        int(1, 33, 550_050),
        int(1, 34, 1_100_100),
    ]
}

/// Row 2 of the fixture: a second line of the same invoice. Header values are
/// repeated by the export, as in the real workbook.
fn second_line() -> Vec<Cell<Data>> {
    first_line()
        .into_iter()
        .map(|cell| {
            let col = cell.get_position().1;
            Cell::new((2, col), cell.get_value().clone())
        })
        .collect()
}

/// Row 3: a second, split-payment invoice.
fn split_payment_invoice() -> Vec<Cell<Data>> {
    vec![
        text(3, 0, "HD300384"),
        datetime(3, 1, 46_359.83),
        text(3, 3, ""),
        text(3, 5, "KH0002"),
        text(3, 6, "KHÁCH MẪU 2"),
        text(3, 11, ""),
        int(3, 12, 150_000),
        int(3, 13, 0),
        int(3, 14, 0),
        int(3, 15, 150_000),
        int(3, 16, 150_000),
        int(3, 17, 100_000),
        int(3, 18, 0),
        int(3, 19, 50_000),
        int(3, 20, 0),
        text(3, 21, "Hoàn thành"),
        text(3, 25, "Sản phẩm mẫu 2"),
        int(3, 29, 1),
        int(3, 30, 150_000),
        int(3, 31, 0),
        int(3, 32, 0),
        int(3, 33, 150_000),
        int(3, 34, 150_000),
    ]
}

fn fixture() -> Range<Data> {
    let mut cells = customer_headers();
    cells.extend(first_line());
    cells.extend(second_line());
    cells.extend(split_payment_invoice());
    Range::from_sparse(cells).expect("fixture within cell limits")
}

fn invoices() -> Vec<InvoiceRecord> {
    parse_range(&fixture(), SHEET).expect("fixture parses")
}

fn find<'a>(invoices: &'a [InvoiceRecord], code: &str) -> &'a InvoiceRecord {
    invoices
        .iter()
        .find(|invoice| invoice.invoice_code == code)
        .unwrap_or_else(|| panic!("missing invoice {code}"))
}

#[test]
fn groups_repeated_header_rows_into_one_invoice_with_its_lines() {
    let all = invoices();

    assert_eq!(all.len(), 2, "expected two distinct invoices");

    let invoice = find(&all, "HD300383");
    assert_eq!(invoice.lines.len(), 2);
    assert_eq!(invoice.invoice_date, "2026-12-03T19:46:28.797+07:00");
    assert_eq!(invoice.status.as_deref(), Some("Hoàn thành"));
    assert_eq!(invoice.customer_code.as_deref(), Some("KH0001"));
    assert_eq!(invoice.customer_name.as_deref(), Some("KHÁCH MẪU"));
    assert_eq!(invoice.gross_amount, Some(499_000));
    assert_eq!(invoice.payable_amount, Some(499_000));
    assert_eq!(invoice.paid_amount, Some(499_000));
    assert_eq!(invoice.debt_amount, Some(0));
}

#[test]
fn maps_invoice_lines_without_losing_source_formatting() {
    let all = invoices();
    let line = &find(&all, "HD300383").lines[0];

    assert_eq!(line.product_code.as_deref(), Some("SP0001"));
    assert_eq!(line.product_barcode.as_deref(), Some("8930000000001"));
    assert_eq!(line.product_name, "Sản phẩm mẫu");
    assert_eq!(line.category_name.as_deref(), Some("Nhóm A"));
    assert_eq!(line.brand_name.as_deref(), Some("Thương hiệu mẫu"));
    assert_eq!(line.unit_name.as_deref(), Some("Hộp"));
    assert_eq!(line.line_note, None);
    assert_eq!(line.quantity, "2");
    assert_eq!(line.unit_price, Some(579_000));
    assert_eq!(line.discount_percent.as_deref(), Some("5"));
    assert_eq!(line.unit_discount, Some(28_950));
    assert_eq!(line.net_unit_price, Some(550_050));
    assert_eq!(line.line_total, Some(1_100_100));
    assert_eq!(line.source_row, 2);
}

#[test]
fn creates_payment_rows_only_for_methods_the_source_reports() {
    let all = invoices();

    let cash_only = find(&all, "HD300383");
    assert_eq!(cash_only.payments.len(), 1);
    assert_eq!(cash_only.payments[0].payment_method, PaymentMethod::Cash);
    assert_eq!(cash_only.payments[0].amount, 499_000);

    let split = find(&all, "HD300384");
    assert_eq!(split.payments.len(), 2);
    assert!(
        split
            .payments
            .iter()
            .any(|p| p.payment_method == PaymentMethod::Cash && p.amount == 100_000)
    );
    assert!(
        split
            .payments
            .iter()
            .any(|p| p.payment_method == PaymentMethod::Wallet && p.amount == 50_000)
    );
}

#[test]
fn empty_optional_cells_become_null_instead_of_empty_strings() {
    let all = invoices();
    let invoice = find(&all, "HD300383");

    assert_eq!(invoice.note, None);
    assert_eq!(invoice.source_updated_at, None);
    assert_eq!(invoice.return_code, None);
    assert_eq!(invoice.lines[0].line_note, None);
}
