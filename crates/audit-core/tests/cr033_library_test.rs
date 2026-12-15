//! CR-033 (Q-33.2): where a library criterion is used, and "Xóa" of one.

mod common;

use audit_core::definition_store::{
    self, DefinitionKind, DefinitionStatus, LOCAL_USER, archive_library_criterion,
    save_library_criterion,
};
use audit_core::workflow_store::criterion_usage;
use serde_json::json;

#[test]
fn usage_lists_the_sets_copying_a_criterion_and_the_workflows_reading_them() {
    let mut conn = common::database();
    let key = common::user_workflow(&mut conn);
    // Set "ao" (read by the user workflow) copies library criterion "kw".
    let sets = DefinitionKind::CriteriaSet;
    let mut ao = definition_store::load(&conn, sets, "ao", 1)
        .unwrap()
        .definition;
    ao["criteria"][0]["lib"] = json!("kw");
    definition_store::save_overwrite(&mut conn, LOCAL_USER, sets, "ao", &ao, None).unwrap();

    let used = criterion_usage(&conn, "kw").unwrap();
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].set_key, "ao");
    assert_eq!(used[0].workflows.len(), 1);
    assert_eq!(used[0].workflows[0].key, key);
    assert_eq!(used[0].workflows[0].versions, vec![1]);
    assert_eq!(criterion_usage(&conn, "other").unwrap(), vec![]);
}

#[test]
fn deleting_archives_the_criterion_and_keeps_it() {
    let mut conn = common::database();
    let criterion = json!({ "id": "kw", "label": "Tên có SALE", "column": "name",
                            "test": { "op": "EQUALS", "value": "x" } });
    save_library_criterion(&mut conn, LOCAL_USER, "kw", &criterion, None).unwrap();
    archive_library_criterion(&mut conn, LOCAL_USER, "kw").unwrap();
    let kind = DefinitionKind::Criterion;
    let stored = definition_store::load(&conn, kind, "kw", 1).unwrap();
    assert_eq!(stored.status, DefinitionStatus::Archived);
    // Twice is harmless; an unknown key is not found.
    archive_library_criterion(&mut conn, LOCAL_USER, "kw").unwrap();
    assert!(archive_library_criterion(&mut conn, LOCAL_USER, "none").is_err());
}
