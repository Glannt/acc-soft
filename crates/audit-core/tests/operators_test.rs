//! WF-113 (CR-010 §6.4): the operator enums and their catalog.

use std::collections::HashSet;
use std::path::PathBuf;

use audit_core::operators::{
    ArithOp, CompareOp, MAX_ROUNDING_SCALE, OperatorInfo, PresenceOp, Rounding, TextOp, catalog,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Each value's catalog code is its JSON code, both ways.
fn codes_round_trip<T>(all: &[T], info: impl Fn(&T) -> OperatorInfo)
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    for op in all {
        let code = info(op).code;
        assert_eq!(serde_json::to_value(op).unwrap(), json!(code));
        assert_eq!(&serde_json::from_value::<T>(json!(code)).unwrap(), op);
    }
}

#[test]
fn catalog_codes_are_the_json_codes() {
    codes_round_trip(&CompareOp::ALL, |op| op.info());
    codes_round_trip(&ArithOp::ALL, |op| op.info());
    codes_round_trip(&TextOp::ALL, |op| op.info());
    codes_round_trip(&PresenceOp::ALL, |op| op.info());
}

#[test]
fn an_unknown_code_is_refused() {
    for code in ["REGEX", "gte", "POW", "", "EVAL"] {
        assert!(
            serde_json::from_value::<CompareOp>(json!(code)).is_err(),
            "{code}"
        );
        assert!(
            serde_json::from_value::<ArithOp>(json!(code)).is_err(),
            "{code}"
        );
        assert!(
            serde_json::from_value::<TextOp>(json!(code)).is_err(),
            "{code}"
        );
    }
}

#[test]
fn every_entry_is_complete_and_unique() {
    let all = catalog();
    assert_eq!(all.len(), 7 + 5 + 9 + 2);
    let codes: HashSet<_> = all.iter().map(|op| op.code).collect();
    assert_eq!(codes.len(), all.len(), "duplicate code");
    for op in &all {
        assert!(
            !op.symbol.is_empty() && !op.name.is_empty() && !op.types.is_empty(),
            "{op:?}"
        );
    }
    // CR-010 §5.3: only the emptiness tests read a blank as false / true.
    for op in &all {
        let blank = serde_json::to_value(op.blank).unwrap();
        let expected = match op.code {
            "HAS_VALUE" => "FALSE",
            "IS_EMPTY" => "TRUE",
            _ => "UNKNOWN",
        };
        assert_eq!(blank, json!(expected), "{}", op.code);
    }
}

#[test]
fn rounding_reads_its_three_forms() {
    let none: Rounding = serde_json::from_value(json!({ "rounding": "NONE" })).unwrap();
    let down: Rounding = serde_json::from_value(json!({ "rounding": "DOWN", "scale": 0 })).unwrap();
    let up: Rounding = serde_json::from_value(json!({ "rounding": "UP", "scale": 2 })).unwrap();
    assert_eq!(
        (none, down, up),
        (
            Rounding::None,
            Rounding::Down { scale: 0 },
            Rounding::Up { scale: 2 }
        )
    );
    assert!(
        serde_json::from_value::<Rounding>(json!({ "rounding": "DOWN" })).is_err(),
        "scale is required"
    );
    assert!(
        serde_json::from_value::<Rounding>(json!({ "rounding": "HALF_UP", "scale": 0 })).is_err()
    );

    assert!(
        Rounding::Up {
            scale: MAX_ROUNDING_SCALE
        }
        .is_valid()
    );
    assert!(
        !Rounding::Down {
            scale: MAX_ROUNDING_SCALE + 1
        }
        .is_valid()
    );
}

/// The browser preview lists the same operators: its JSON copy must match.
/// Regenerate with `UPDATE_OPERATORS=1 cargo test -p audit-core --test operators_test`.
#[test]
fn the_preview_copy_matches_the_catalog() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src/seeds/operators.json");
    let current = serde_json::to_value(catalog()).unwrap();
    if std::env::var_os("UPDATE_OPERATORS").is_some() {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&current).unwrap() + "\n",
        )
        .unwrap();
    }
    let copy: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        copy, current,
        "apps/desktop/src/seeds/operators.json is out of date"
    );
}
