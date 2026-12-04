//! Parser for the `KiotViet` invoice-detail export (`HOA DON NGAY`).
//!
//! Each product line repeats its invoice header, so rows are grouped back into
//! one [`InvoiceRecord`] per invoice code with a list of lines and the payment
//! methods the source actually reports.

use std::collections::HashMap;
use std::path::Path;

use calamine::{Data, Range};

use crate::cell;
use crate::error::ImportError;
use crate::time::to_vietnam_iso;
use crate::workbook::read_first_sheet;

pub use crate::model::PaymentMethod;

/// One payment method total reported by the export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentRecord {
    pub payment_method: PaymentMethod,
    pub amount: i64,
    pub source_row: i64,
}

/// One product line of an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceLineRecord {
    pub product_barcode: Option<String>,
    pub product_code: Option<String>,
    pub product_name: String,
    pub category_name: Option<String>,
    pub brand_name: Option<String>,
    pub unit_name: Option<String>,
    pub line_note: Option<String>,
    pub quantity: String,
    pub unit_price: Option<i64>,
    pub discount_percent: Option<String>,
    pub unit_discount: Option<i64>,
    pub net_unit_price: Option<i64>,
    pub line_total: Option<i64>,
    pub source_row: i64,
}

/// One invoice header with its lines and payments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceRecord {
    pub invoice_code: String,
    pub invoice_date: String,
    pub source_created_at: Option<String>,
    pub source_updated_at: Option<String>,
    pub return_code: Option<String>,
    pub customer_code: Option<String>,
    pub customer_name: Option<String>,
    pub price_list: Option<String>,
    pub seller_name: Option<String>,
    pub creator_name: Option<String>,
    pub note: Option<String>,
    pub status: Option<String>,
    pub gross_amount: Option<i64>,
    pub discount_amount: Option<i64>,
    pub other_income_amount: Option<i64>,
    pub payable_amount: Option<i64>,
    pub paid_amount: Option<i64>,
    pub debt_amount: Option<i64>,
    pub source_sheet: String,
    pub source_row: i64,
    pub lines: Vec<InvoiceLineRecord>,
    pub payments: Vec<PaymentRecord>,
}

/// Opens an invoice-detail workbook and parses its first worksheet.
///
/// # Errors
///
/// Returns [`ImportError`] when the workbook cannot be opened, the header row
/// is missing, or a required invoice or line field cannot be read.
pub fn parse_file(path: &Path) -> Result<Vec<InvoiceRecord>, ImportError> {
    let (sheet, range) = read_first_sheet(path)?;
    parse_range(&range, &sheet)
}

/// Parses an already-loaded worksheet range.
///
/// # Errors
///
/// Returns [`ImportError`] when the header row is missing or a required invoice
/// or line field cannot be read.
pub fn parse_range(
    range: &Range<Data>,
    sheet_name: &str,
) -> Result<Vec<InvoiceRecord>, ImportError> {
    let (start_row, start_col) = range
        .start()
        .ok_or(ImportError::Missing("worksheet data"))?;
    let (end_row, end_col) = range.end().ok_or(ImportError::Missing("worksheet data"))?;

    let header_row = (start_row..=end_row)
        .find(|&row| text_at(range, row, start_col).as_deref() == Some("Mã hóa đơn"))
        .ok_or(ImportError::Missing("Mã hóa đơn"))?;
    let columns = HeaderIndex::read(range, header_row, start_col, end_col);

    let mut invoices: Vec<InvoiceRecord> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();

    for row in (header_row + 1)..=end_row {
        let Some(invoice_code) = text_field(range, &columns, row, "Mã hóa đơn") else {
            continue;
        };

        let position = if let Some(&position) = positions.get(&invoice_code) {
            position
        } else {
            let invoice = build_invoice(range, &columns, row, &invoice_code, sheet_name)?;
            invoices.push(invoice);
            positions.insert(invoice_code.clone(), invoices.len() - 1);
            invoices.len() - 1
        };

        let line = build_line(range, &columns, row)?;
        invoices[position].lines.push(line);
    }

    Ok(invoices)
}

fn build_invoice(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    invoice_code: &str,
    sheet_name: &str,
) -> Result<InvoiceRecord, ImportError> {
    let invoice_date = to_vietnam_iso(
        datetime_field(range, columns, row, "Thời gian")
            .ok_or(ImportError::Missing("Thời gian"))?,
    );

    let payable_amount = amount_field(range, columns, row, "Khách cần trả");
    let paid_amount = amount_field(range, columns, row, "Khách đã trả");
    let debt_amount = payable_amount
        .zip(paid_amount)
        .map(|(payable, paid)| payable - paid);

    let mut invoice = InvoiceRecord {
        invoice_code: invoice_code.to_string(),
        invoice_date,
        source_created_at: datetime_field(range, columns, row, "Thời gian tạo").map(to_vietnam_iso),
        source_updated_at: datetime_field(range, columns, row, "Ngày cập nhật").map(to_vietnam_iso),
        return_code: text_field(range, columns, row, "Mã trả hàng"),
        customer_code: text_field(range, columns, row, "Mã khách hàng"),
        customer_name: text_field(range, columns, row, "Tên khách hàng"),
        price_list: text_field(range, columns, row, "Bảng giá"),
        seller_name: text_field(range, columns, row, "Người bán"),
        creator_name: text_field(range, columns, row, "Người tạo"),
        note: text_field(range, columns, row, "Ghi chú"),
        status: text_field(range, columns, row, "Trạng thái"),
        gross_amount: amount_field(range, columns, row, "Tổng tiền hàng"),
        discount_amount: amount_field(range, columns, row, "Giảm giá hóa đơn"),
        other_income_amount: amount_field(range, columns, row, "Thu khác"),
        payable_amount,
        paid_amount,
        debt_amount,
        source_sheet: sheet_name.to_string(),
        source_row: i64::from(row) + 1,
        lines: Vec::new(),
        payments: build_payments(range, columns, row),
    };

    invoice
        .payments
        .sort_by_key(|payment| payment.payment_method.as_str());
    Ok(invoice)
}

fn build_payments(range: &Range<Data>, columns: &HeaderIndex, row: u32) -> Vec<PaymentRecord> {
    const METHODS: [(&str, PaymentMethod); 4] = [
        ("Tiền mặt", PaymentMethod::Cash),
        ("Thẻ", PaymentMethod::Card),
        ("Ví", PaymentMethod::Wallet),
        ("Chuyển khoản", PaymentMethod::Transfer),
    ];

    METHODS
        .into_iter()
        .filter_map(|(label, payment_method)| {
            let amount = amount_field(range, columns, row, label)?;
            // A zero cell means the source reports no payment of that method.
            (amount != 0).then(|| PaymentRecord {
                payment_method,
                amount,
                source_row: i64::from(row) + 1,
            })
        })
        .collect()
}

fn build_line(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
) -> Result<InvoiceLineRecord, ImportError> {
    let product_name =
        text_field(range, columns, row, "Tên hàng").ok_or(ImportError::Missing("Tên hàng"))?;
    let quantity =
        decimal_field(range, columns, row, "Số lượng").ok_or(ImportError::Missing("Số lượng"))?;

    Ok(InvoiceLineRecord {
        product_barcode: text_field(range, columns, row, "Mã vạch"),
        product_code: text_field(range, columns, row, "Mã hàng"),
        product_name,
        category_name: text_field(range, columns, row, "Nhóm hàng"),
        brand_name: text_field(range, columns, row, "Thương hiệu"),
        unit_name: text_field(range, columns, row, "ĐVT"),
        line_note: text_field(range, columns, row, "Ghi chú hàng hóa"),
        quantity,
        unit_price: amount_field(range, columns, row, "Đơn giá"),
        discount_percent: decimal_field(range, columns, row, "Giảm giá %"),
        unit_discount: amount_field(range, columns, row, "Giảm giá"),
        net_unit_price: amount_field(range, columns, row, "Giá bán"),
        line_total: amount_field(range, columns, row, "Thành tiền"),
        source_row: i64::from(row) + 1,
    })
}

struct HeaderIndex {
    columns: HashMap<String, u32>,
}

impl HeaderIndex {
    fn read(range: &Range<Data>, row: u32, start_col: u32, end_col: u32) -> Self {
        let mut columns = HashMap::new();
        for col in start_col..=end_col {
            if let Some(name) = text_at(range, row, col) {
                columns.entry(name).or_insert(col);
            }
        }
        Self { columns }
    }

    fn col(&self, name: &str) -> Option<u32> {
        self.columns.get(name).copied()
    }
}

fn text_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    range.get_value((row, col)).and_then(cell::string)
}

fn text_field(range: &Range<Data>, columns: &HeaderIndex, row: u32, name: &str) -> Option<String> {
    columns.col(name).and_then(|col| text_at(range, row, col))
}

fn amount_field(range: &Range<Data>, columns: &HeaderIndex, row: u32, name: &str) -> Option<i64> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::integer)
}

fn decimal_field(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    name: &str,
) -> Option<String> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::decimal_text)
}

fn datetime_field(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    name: &str,
) -> Option<chrono::NaiveDateTime> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::datetime)
}
