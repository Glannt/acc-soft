//! FOUND-009 — fixture and golden-data policy (AGENTS.md §9.2, plan.md).
//!
//! Every case directory under `tests/fixtures/` and `tests/golden/` carries a
//! `manifest.json` that pins each file by SHA-256, so a fixture cannot change
//! silently. Golden cases also need an owner and an approval reference before
//! they may be marked `APPROVED`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fixture,
    Golden,
}

/// Checks every case directory directly under `root` and returns violations.
/// Plain files at the root (such as `README.md`) are policy documents.
fn check_tree(root: &Path, kind: Kind) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return vec![format!("{}: directory is missing", root.display())];
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs.iter().flat_map(|dir| check_case(dir, kind)).collect()
}

fn check_case(dir: &Path, kind: Kind) -> Vec<String> {
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let mut violations = Vec::new();
    let mut fail = |message: String| violations.push(format!("{name}: {message}"));

    let Ok(text) = fs::read_to_string(dir.join("manifest.json")) else {
        fail("missing manifest.json".to_string());
        return violations;
    };
    let manifest: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => {
            fail(format!("manifest.json is not valid JSON: {error}"));
            return violations;
        }
    };
    let text_field = |key: &str| {
        manifest[key]
            .as_str()
            .filter(|value| !value.trim().is_empty())
    };

    if text_field("id").is_none() {
        fail("id is required".to_string());
    }
    if manifest["version"]
        .as_u64()
        .is_none_or(|version| version == 0)
    {
        fail("version must be a positive integer".to_string());
    }
    if !matches!(text_field("personal_data"), Some("none" | "masked")) {
        fail("personal_data must be \"none\" or \"masked\" (AGENTS.md §6.3)".to_string());
    }

    if kind == Kind::Golden {
        match text_field("status") {
            Some("DRAFT") => {}
            Some("APPROVED") => {
                for key in ["owner", "approval_ref", "approved_at"] {
                    if text_field(key).is_none() {
                        fail(format!("APPROVED requires {key}"));
                    }
                }
            }
            _ => fail("status must be DRAFT or APPROVED".to_string()),
        }
    }

    let mut listed = BTreeSet::new();
    for file in manifest["files"].as_array().into_iter().flatten() {
        let (Some(path), Some(expected)) = (file["path"].as_str(), file["sha256"].as_str()) else {
            fail("every files[] entry needs path and sha256".to_string());
            continue;
        };
        listed.insert(path.to_string());
        match fs::read(dir.join(path)) {
            Ok(bytes) if sha256(&bytes) == expected => {}
            Ok(_) => fail(format!(
                "sha256 mismatch for {path}: fixtures are immutable, add a new version instead"
            )),
            Err(_) => fail(format!("missing file {path}")),
        }
    }

    let mut actual: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|file| file != "manifest.json")
        .collect();
    actual.sort();
    for file in actual {
        if !listed.contains(&file) {
            fail(format!("unlisted file {file}"));
        }
    }

    violations
}

// ---------------------------------------------------------------------------
// The repository itself must comply.
// ---------------------------------------------------------------------------

fn repo_tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests")
}

#[test]
fn repository_fixtures_and_golden_cases_comply() {
    let fixtures = repo_tests().join("fixtures");
    let golden = repo_tests().join("golden");
    assert!(
        fixtures.join("README.md").is_file(),
        "tests/fixtures/README.md is required"
    );
    assert!(
        golden.join("README.md").is_file(),
        "tests/golden/README.md is required"
    );

    let mut violations = check_tree(&fixtures, Kind::Fixture);
    violations.extend(check_tree(&golden, Kind::Golden));
    assert!(violations.is_empty(), "{violations:#?}");
}

// ---------------------------------------------------------------------------
// The checker itself.
// ---------------------------------------------------------------------------

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn case(root: &Path, name: &str, manifest: &Value, files: &[(&str, &str)]) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    for (file, content) in files {
        fs::write(dir.join(file), content).unwrap();
    }
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    dir
}

fn fixture_manifest(files: &[(&str, &str)]) -> Value {
    serde_json::json!({
        "id": "invoice-basic",
        "version": 1,
        "description": "Một hóa đơn một dòng",
        "personal_data": "none",
        "files": files.iter().map(|(path, content)| serde_json::json!({
            "path": path,
            "sha256": sha256(content.as_bytes()),
        })).collect::<Vec<_>>(),
    })
}

fn golden_manifest(status: &str, owner: Option<&str>, approval: Option<&str>) -> Value {
    let mut manifest = fixture_manifest(&[("expected.json", "{}")]);
    manifest["status"] = Value::from(status);
    if let Some(owner) = owner {
        manifest["owner"] = Value::from(owner);
    }
    if let Some(approval) = approval {
        manifest["approval_ref"] = Value::from(approval);
        manifest["approved_at"] = Value::from("2026-12-04");
    }
    manifest
}

fn assert_violation(violations: &[String], needle: &str) {
    assert!(
        violations
            .iter()
            .any(|violation| violation.contains(needle)),
        "expected a violation containing {needle:?}, got {violations:#?}"
    );
}

#[test]
fn a_well_formed_fixture_passes() {
    let root = tempfile::tempdir().unwrap();
    let files = [("input.csv", "a,b\n1,2\n")];
    case(
        root.path(),
        "invoice-basic",
        &fixture_manifest(&files),
        &files,
    );
    assert_eq!(
        check_tree(root.path(), Kind::Fixture),
        [] as [std::string::String; 0]
    );
}

#[test]
fn an_edited_fixture_file_is_caught_by_its_hash() {
    let root = tempfile::tempdir().unwrap();
    let files = [("input.csv", "a,b\n1,2\n")];
    let dir = case(
        root.path(),
        "invoice-basic",
        &fixture_manifest(&files),
        &files,
    );
    fs::write(dir.join("input.csv"), "a,b\n1,3\n").unwrap();

    assert_violation(&check_tree(root.path(), Kind::Fixture), "sha256 mismatch");
}

#[test]
fn missing_and_unlisted_files_are_caught() {
    let root = tempfile::tempdir().unwrap();
    let files = [("input.csv", "x")];
    let dir = case(
        root.path(),
        "invoice-basic",
        &fixture_manifest(&files),
        &files,
    );
    fs::remove_file(dir.join("input.csv")).unwrap();
    fs::write(dir.join("extra.csv"), "y").unwrap();

    let violations = check_tree(root.path(), Kind::Fixture);
    assert_violation(&violations, "missing file input.csv");
    assert_violation(&violations, "unlisted file extra.csv");
}

#[test]
fn a_case_without_manifest_or_privacy_declaration_is_caught() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("no-manifest")).unwrap();
    let mut manifest = fixture_manifest(&[]);
    manifest.as_object_mut().unwrap().remove("personal_data");
    case(root.path(), "no-privacy", &manifest, &[]);

    let violations = check_tree(root.path(), Kind::Fixture);
    assert_violation(&violations, "no-manifest: missing manifest.json");
    assert_violation(&violations, "no-privacy: personal_data must be");
}

#[test]
fn approved_golden_cases_need_owner_and_approval() {
    let root = tempfile::tempdir().unwrap();
    let expected = [("expected.json", "{}")];
    case(
        root.path(),
        "approved-ok",
        &golden_manifest("APPROVED", Some("Kế toán trưởng"), Some("BR-APP-001")),
        &expected,
    );
    case(
        root.path(),
        "approved-bad",
        &golden_manifest("APPROVED", None, None),
        &expected,
    );
    case(
        root.path(),
        "draft",
        &golden_manifest("DRAFT", None, None),
        &expected,
    );
    case(
        root.path(),
        "weird",
        &golden_manifest("FINAL", None, None),
        &expected,
    );

    let violations = check_tree(root.path(), Kind::Golden);
    assert_violation(&violations, "approved-bad: APPROVED requires owner");
    assert_violation(&violations, "approved-bad: APPROVED requires approval_ref");
    assert_violation(&violations, "weird: status must be DRAFT or APPROVED");
    assert!(
        !violations
            .iter()
            .any(|v| v.starts_with("approved-ok") || v.starts_with("draft")),
        "{violations:#?}"
    );
}

#[test]
fn readme_files_at_the_root_are_not_cases() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("README.md"), "policy").unwrap();
    assert_eq!(
        check_tree(root.path(), Kind::Golden),
        [] as [std::string::String; 0]
    );
}
