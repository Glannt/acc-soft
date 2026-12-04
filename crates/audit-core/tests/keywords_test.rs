//! AC-DG-001 / AC-DG-002 and spec §10.2: configurable SALE keywords.

use audit_core::input::{InvoiceInput, LineInput};
use audit_core::rules::{SaleKeywords, check_discounts, sale_keyword, validate_keywords};

fn set(version: i64, keywords: &[&str]) -> SaleKeywords {
    SaleKeywords {
        version,
        keywords: keywords.iter().map(|k| (*k).to_string()).collect(),
    }
}

#[test]
fn the_default_set_is_the_cr001_keyword() {
    let default = SaleKeywords::default();
    assert_eq!(
        (default.version, default.keywords.clone()),
        (1, vec!["SALE".to_string()])
    );
}

#[test]
fn any_configured_keyword_matches_as_a_whole_word_ignoring_case() {
    let keywords = set(2, &["SALE", "XẢ KHO", "KM"]);

    let found = sale_keyword("Áo thun xả kho 2026", &keywords).unwrap();
    assert_eq!(found.keyword, "XẢ KHO");
    assert_eq!(found.matched_text, "xả kho");

    assert_eq!(
        sale_keyword("Sữa (KM) 900g", &keywords).unwrap().keyword,
        "KM"
    );
    assert_eq!(
        sale_keyword("KMART túi", &keywords),
        None,
        "KM inside KMART"
    );
    assert_eq!(
        sale_keyword("Xả khoáng", &keywords),
        None,
        "XẢ KHO inside XẢ KHOÁNG"
    );
}

#[test]
fn dg06_records_which_keyword_and_set_version_matched() {
    let invoice = InvoiceInput {
        code: "HD1".to_string(),
        source_row: 2,
        status: None,
        gross: Some(95_000),
        discount: Some(0),
        other_income: Some(0),
        payable: Some(95_000),
        paid: Some(95_000),
        debt: Some(0),
        lines: vec![LineInput {
            source_row: 2,
            product_name: "Áo thun xả kho".to_string(),
            unit_discount: Some(5_000),
            discount_percent: Some("5".to_string()),
        }],
    };

    let none = check_discounts(std::slice::from_ref(&invoice), &SaleKeywords::default());
    assert!(none.is_empty(), "SALE alone does not match: {none:#?}");

    let findings = check_discounts(&[invoice], &set(3, &["SALE", "XẢ KHO"]));
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule_code, "DG06");
    assert_eq!(findings[0].evidence["keyword"], "XẢ KHO");
    assert_eq!(findings[0].evidence["matched_text"], "xả kho");
    assert_eq!(findings[0].evidence["keyword_set_version"], 3);
}

#[test]
fn keyword_lists_are_validated_before_saving() {
    assert_eq!(
        validate_keywords(&["  sale ".to_string(), "Xả kho".to_string()]).unwrap(),
        vec!["SALE".to_string(), "XẢ KHO".to_string()],
        "trimmed and upper-cased"
    );
    for (input, code) in [
        (vec![], "KEYWORDS_EMPTY"),
        (vec!["   ".to_string()], "KEYWORD_BLANK"),
        (
            vec!["SALE".to_string(), "sale".to_string()],
            "KEYWORD_DUPLICATE",
        ),
        (vec!["SALE*".to_string()], "KEYWORD_INVALID_CHARACTER"),
        (vec!["A".repeat(41)], "KEYWORD_TOO_LONG"),
        (
            (0..31).map(|i| format!("K{i}")).collect(),
            "KEYWORDS_TOO_MANY",
        ),
    ] {
        let error = validate_keywords(&input).unwrap_err();
        assert_eq!(error.code(), code, "{input:?}");
    }
}
