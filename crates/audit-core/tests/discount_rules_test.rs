//! Discount checks the owner asked for on 29/12/2026, built by configuration
//! only (`tests/fixtures/discount_rules.json`). Synthetic cells; expected
//! results follow the owner's wording (user configuration), not accounting rules.

use std::collections::BTreeMap;

use audit_core::criteria::{CriteriaSet, Outcome, Truth, evaluate};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::Value;

fn set(key: &str) -> CriteriaSet {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/discount_rules.json")).unwrap();
    serde_json::from_value(fixture["criteria_sets"][key].clone()).unwrap()
}

fn columns() -> Vec<ColumnSpec> {
    [
        ("ten_hang", ColumnType::Text),
        ("giam_gia_pct", ColumnType::Percent),
        ("giam_gia", ColumnType::Money),
        ("tong_tien_hang", ColumnType::Money),
        ("giam_gia_hoa_don", ColumnType::Money),
    ]
    .map(|(key, data_type)| ColumnSpec {
        key: key.into(),
        label: None,
        letter: None,
        data_type,
        required: false,
    })
    .into()
}

/// `cells`: product, Giảm giá %, Giảm giá, Tổng tiền hàng, Giảm giá hóa đơn.
fn line(row: u32, cells: (&str, &str, i64, i64, i64)) -> TableRecord {
    let (product, pct, discount, total, invoice_discount) = cells;
    let cells: BTreeMap<String, TableCell> = [
        ("ten_hang", CellValue::Text(product.into())),
        ("giam_gia_pct", CellValue::Decimal(pct.into())),
        ("giam_gia", CellValue::Money(discount)),
        ("tong_tien_hang", CellValue::Money(total)),
        ("giam_gia_hoa_don", CellValue::Money(invoice_discount)),
    ]
    .map(|(key, value)| {
        let cell = TableCell {
            raw: Some("x".into()),
            value,
            column: "A".into(),
            row: None,
        };
        (key.to_string(), cell)
    })
    .into();
    TableRecord {
        row: row.into(),
        cells,
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

/// The ids of the rules each line fails.
fn failed(key: &str, lines: &[(&str, &str, i64, i64, i64)]) -> Vec<Vec<String>> {
    let records: Vec<_> = (2..).zip(lines).map(|(row, l)| line(row, *l)).collect();
    evaluate(&set(key), &columns(), &records)
        .unwrap()
        .into_iter()
        .map(|result| {
            let failed: Vec<String> = result
                .rules
                .into_iter()
                .filter(|(_, truth)| *truth == Truth::True)
                .map(|(id, _)| id)
                .collect();
            assert_eq!(result.outcome == Outcome::FullMatch, !failed.is_empty());
            failed
        })
        .collect()
}

/// One tree: SALE is left to R1 and R2; a tagged product is 10 %; any other
/// product is 5 % on the line or, above 3 000 000, 5 % on the invoice.
/// Discounted on the product means not on the invoice, and the reverse.
#[test]
fn discounts_follow_the_nested_rules() {
    const TAG: &str = "co_ma.pct_10";
    const TAG_INVOICE: &str = "co_ma.co_hd";
    const LINE: &str = "giam_sp.pct_5";
    const BOTH: &str = "giam_sp.co_hd";
    const ORDER: &str = "don_3tr.hd_5";
    const VND: &str = "giam_vnd.co_pct";
    let big = 3_315_000;
    let cases: [(_, &[&str]); 31] = [
        // The name starts with a tag, in any case: exactly 10 %.
        (("ATN Kem", "10", 10_000, 90_000, 0), &[]),
        (("asn sữa", "10", 10_000, 90_000, 0), &[]),
        (("QJN Kem", "10", 10_000, 90_000, 0), &[]),
        (("VN Kem", "5", 5_000, 95_000, 0), &[TAG]),
        (("TXN túi", "0", 0, 100_000, 0), &[TAG]),
        (("QSN Kem", "0", 0, 100_000, 0), &[TAG]),
        (("QJN Kem", "0", 0, big, 0), &[TAG]),
        (("TXN Kem", "10", 10_000, big, 0), &[]),
        // ... and never with an invoice discount.
        (("TXN Kem", "10", 10_000, big, 165_750), &[TAG_INVOICE]),
        (("TXN Kem", "0", 0, big, 165_750), &[TAG, TAG_INVOICE]),
        // Another word, or a tag that is not first, is not the tag.
        (("VNA Kem", "0", 0, 100_000, 0), &[]),
        (("Kem VN", "0", 0, 100_000, 0), &[]),
        // Other products: no discount, or exactly 5 %. KiotViet writes the
        // money of a % discount too, so that alone is not a VND discount.
        (("Kem", "0", 0, 100_000, 0), &[]),
        (("Kem", "5", 5_000, 95_000, 0), &[]),
        (("Kem", "15", 15_000, 85_000, 0), &[LINE]),
        (("Kem", "10", 10_000, 90_000, 0), &[LINE]),
        (("Kem", "4.99", 4_990, 95_010, 0), &[LINE]),
        // A discount in VND: money without a percentage.
        (("Kem", "0", 5_000, 95_000, 0), &[LINE, VND]),
        (("ATN Kem", "0", 10_000, 90_000, 0), &[TAG, VND]),
        // On the product or on the invoice, not both.
        (("Kem", "5", 5_000, 95_000, 4_750), &[BOTH]),
        (("Kem", "5", 5_000, big, 165_750), &[BOTH]),
        // Above 3 000 000 one of the two is there; at it, none is needed.
        (("Kem", "0", 0, 3_000_000, 0), &[]),
        (("Kem", "0", 0, 3_000_001, 0), &[ORDER]),
        (("Kem", "0", 0, big, 0), &[ORDER]),
        (("Kem", "0", 0, big, 165_750), &[]),
        (("Kem", "5", 5_000, big, 0), &[]),
        (("Kem", "0", 0, big, 165_749), &[ORDER]),
        (("Kem", "0", 0, big, 331_500), &[ORDER]),
        // SALE products belong to R1 and R2.
        (("Kem SALE", "15", 15_000, 85_000, 0), &[]),
        (("VN Kem SALE", "0", 0, 100_000, 0), &[]),
        (("Kem SALE", "0", 0, big, 0), &[]),
    ];
    let got = failed("giam_gia_san_pham", &cases.map(|(line, _)| line));
    for ((line, expected), got) in cases.iter().zip(got) {
        assert_eq!(&got, expected, "{line:?}");
    }
}
