//! LNK-007 (CR-044 §7): "Trả hàng và mua lại" (spec.md §6.2) built from the
//! ordinary steps only. `fixtures/returns_and_repurchase.json` is what a user
//! would set up; the app ships none of it (AC-DYN-003). The six examples are
//! those of spec.md §6.2; the other cases state its rules NV-TH-01…06 one by
//! one. All rows are made up. None of it is an accountant-approved result.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::criteria::Outcome;
use audit_core::definition_store::{self, DefinitionKind, LOCAL_USER};
use audit_core::finding::{Finding, Severity};
use audit_core::workflow_store::{EditorRun, create_workflow, rerun, run_draft, run_from_editor};
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

/// Thousands of đồng by method: cash, card, wallet, transfer.
type Paid = [i32; 4];

/// The text cells of an Excel row, then its amounts in thousands.
type Row = (Vec<String>, Vec<i32>);

const RETURNED: &str = "03/12/2026 10:00:00";
const SAME_DAY: &str = "03/12/2026 08:00:00";
const DAY_BEFORE: &str = "02/12/2026 08:00:00";
const NEAR: &str = "03/12/2026 10:03:00";
const NEAR_BEFORE: &str = "03/12/2026 09:56:00";

/// One return, its original order and the customer's other orders.
struct Case {
    code: &'static str,
    refund: Paid,
    /// When and how the original order was paid; `None` = not in the files.
    original: Option<(&'static str, Paid)>,
    others: Vec<(&'static str, Paid)>,
    wanted: Wanted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Wanted {
    Passes,
    /// The findings' rules, by the name the user gave them.
    Fails(&'static [&'static str]),
    NotEnoughData,
    /// The purchase is judged, the original order cannot be.
    FailsAndNotEnoughData(&'static [&'static str]),
}
use Wanted::{Fails, FailsAndNotEnoughData, NotEnoughData, Passes};

fn case(
    code: &'static str,
    refund: Paid,
    original: Option<(&'static str, Paid)>,
    others: &[(&'static str, Paid)],
    wanted: Wanted,
) -> Case {
    Case {
        code,
        refund,
        original,
        others: others.to_vec(),
        wanted,
    }
}

const WALLET: Paid = [0, 0, 700, 0];
const CASH: Paid = [700, 0, 0, 0];

/// The table "Ví dụ" of spec.md §6.2, in its order. Where the table names no
/// original order it is one of the day before, which asks for nothing.
fn examples() -> Vec<Case> {
    let before = Some((DAY_BEFORE, WALLET));
    vec![
        case("VD1", CASH, before, &[(NEAR, [700, 0, 300, 0])], Passes),
        case("VD2", CASH, before, &[(NEAR, [1000, 0, 0, 0])], Passes),
        case(
            "VD3",
            CASH,
            before,
            &[(NEAR, [0, 0, 1000, 0])],
            Fails(&["NV-TH-03"]),
        ),
        case(
            "VD4",
            [200, 0, 500, 0],
            before,
            &[(NEAR, [0, 0, 500, 0])],
            Passes,
        ),
        case(
            "VD5",
            WALLET,
            before,
            &[(NEAR, [0, 0, 500, 0])],
            Fails(&["NV-TH-04"]),
        ),
        case(
            "VD6",
            [200, 0, 500, 0],
            Some((SAME_DAY, WALLET)),
            &[(NEAR, [0, 0, 500, 0])],
            Passes,
        ),
    ]
}

fn rules() -> Vec<Case> {
    let same = |paid| Some((SAME_DAY, paid));
    vec![
        // NV-TH-01, NV-TH-02: no other order.
        case("R1A", [300, 0, 0, 0], same(CASH), &[], Passes),
        case("R1B", CASH, same(WALLET), &[], Fails(&["NV-TH-01"])),
        case(
            "R1C",
            CASH,
            same([500, 0, 500, 0]),
            &[],
            Fails(&["NV-TH-01"]),
        ),
        case("R2", CASH, Some((DAY_BEFORE, WALLET)), &[], Passes),
        // An order of the customer outside the minutes is not a new purchase.
        case(
            "R2B",
            CASH,
            Some((DAY_BEFORE, WALLET)),
            &[("03/12/2026 10:06:00", [0, 0, 1000, 0])],
            Passes,
        ),
        // NV-TH-05: one suitable order is enough; none is one finding.
        case(
            "R5A",
            CASH,
            Some((DAY_BEFORE, WALLET)),
            &[(NEAR, [0, 0, 900, 0]), (NEAR_BEFORE, CASH)],
            Passes,
        ),
        case(
            "R5B",
            WALLET,
            Some((DAY_BEFORE, WALLET)),
            &[(NEAR, [900, 0, 0, 0]), (NEAR_BEFORE, [0, 0, 500, 0])],
            Fails(&["NV-TH-03", "NV-TH-04"]),
        ),
        // NV-TH-06: the original order of the same day is checked as well.
        case("R6A", CASH, same(CASH), &[(NEAR, CASH)], Passes),
        case(
            "R6B",
            CASH,
            same(WALLET),
            &[(NEAR, CASH)],
            Fails(&["NV-TH-06"]),
        ),
        // No order passes: one by its original order, one by its difference.
        case(
            "R6C",
            WALLET,
            same(CASH),
            &[(NEAR, WALLET), (NEAR_BEFORE, [0, 0, 500, 0])],
            Fails(&["NV-TH-04", "NV-TH-06"]),
        ),
        // Every method is compared with its own.
        case("P1", [0, 700, 0, 0], same([0, 700, 0, 0]), &[], Passes),
        case(
            "P2",
            [0, 700, 0, 0],
            same([0, 0, 0, 700]),
            &[],
            Fails(&["NV-TH-01"]),
        ),
        case("P3", [0, 0, 0, 700], same([0, 0, 0, 700]), &[], Passes),
        case(
            "P4",
            [0, 0, 0, 700],
            Some((DAY_BEFORE, WALLET)),
            &[(NEAR, [0, 700, 0, 0])],
            Fails(&["NV-TH-03"]),
        ),
        case(
            "P5",
            [200, 300, 0, 200],
            Some((DAY_BEFORE, WALLET)),
            &[(NEAR, [0, 300, 0, 200])],
            Passes,
        ),
        case(
            "P6",
            [0, 300, 0, 400],
            Some((DAY_BEFORE, WALLET)),
            &[(NEAR, [0, 300, 0, 200])],
            Fails(&["NV-TH-04"]),
        ),
        // An original order not in the files is not "another day" (AC-10),
        // and the new order is still judged.
        case("G1", CASH, None, &[], NotEnoughData),
        case("G2", CASH, None, &[(NEAR, CASH)], NotEnoughData),
        case(
            "G3",
            CASH,
            None,
            &[(NEAR, WALLET)],
            FailsAndNotEnoughData(&["NV-TH-03"]),
        ),
        // Bought less: the original order is not looked at (NV-TH-04).
        case("G4", CASH, None, &[(NEAR, [500, 0, 0, 0])], Passes),
    ]
}

fn sheet(dir: &Path, name: &str, heads: &[&str], rows: &[Row]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, head) in (0..).zip(heads) {
        sheet.write_string(0, col, *head).unwrap();
    }
    for (row, (texts, amounts)) in (1..).zip(rows) {
        for (col, text) in (0..).zip(texts) {
            if !text.is_empty() {
                sheet.write_string(row, col, text).unwrap();
            }
        }
        for (col, amount) in (u16::try_from(texts.len()).unwrap()..).zip(amounts) {
            sheet.write_number(row, col, amount * 1000).unwrap();
        }
    }
    let path = dir.join(name);
    book.save(&path).unwrap();
    path
}

const METHODS: [&str; 4] = ["Tiền mặt", "Thẻ", "Ví", "Chuyển khoản"];

fn amounts(paid: Paid, extra: &[i32]) -> Vec<i32> {
    extra.iter().copied().chain(paid).collect()
}

struct Shop {
    returns: Vec<Row>,
    /// Orders by the day file they are in.
    orders: BTreeMap<String, Vec<Row>>,
}

impl Shop {
    fn new(cases: &[Case]) -> Self {
        let mut shop = Self {
            returns: Vec::new(),
            orders: BTreeMap::new(),
        };
        for c in cases {
            let customer = format!("KH-{}", c.code);
            shop.give_back(
                c.code,
                &format!("GOC-{}", c.code),
                &customer,
                c.refund,
                true,
            );
            if let Some((at, paid)) = c.original {
                shop.order(&format!("GOC-{}", c.code), at, &customer, paid);
            }
            for (i, (at, paid)) in c.others.iter().enumerate() {
                shop.order(&format!("MUA-{}-{i}", c.code), at, &customer, *paid);
            }
        }
        shop
    }

    fn give_back(
        &mut self,
        code: &str,
        original: &str,
        customer: &str,
        paid: Paid,
        refunded: bool,
    ) {
        let total: i32 = paid.iter().sum();
        // KiotViet writes the refunded amount as a negative number.
        let back = if refunded { -total } else { 0 };
        self.returns.push((
            [code, RETURNED, original, customer]
                .map(String::from)
                .into(),
            amounts(paid, &[total, back]),
        ));
    }

    fn order(&mut self, code: &str, at: &str, customer: &str, paid: Paid) {
        self.order_of(paid.iter().sum(), code, at, customer, paid);
    }

    /// An order of `due` that may not be paid in full.
    fn order_of(&mut self, due: i32, code: &str, at: &str, customer: &str, paid: Paid) {
        self.orders.entry(at[..2].to_string()).or_default().push((
            [code, at, customer].map(String::from).into(),
            amounts(paid, &[due]),
        ));
    }

    fn files(&self, dir: &Path) -> BTreeMap<String, Vec<PathBuf>> {
        let heads = |own: &[&'static str]| [own, &METHODS].concat();
        let returns = sheet(
            dir,
            "TRA HANG.xlsx",
            &heads(&[
                "Mã trả hàng",
                "Thời gian",
                "Mã hóa đơn",
                "Mã khách hàng",
                "Cần trả khách",
                "Đã trả khách",
            ]),
            &self.returns,
        );
        let orders = self
            .orders
            .iter()
            .map(|(day, rows)| {
                sheet(
                    dir,
                    &format!("HOA DON {day}.12.26.xlsx"),
                    &heads(&["Mã hóa đơn", "Thời gian", "Mã khách hàng", "Khách cần trả"]),
                    rows,
                )
            })
            .collect();
        BTreeMap::from([("tra".into(), vec![returns]), ("hd".into(), orders)])
    }
}

/// The user's configuration, saved; and the workflow that uses it.
fn ready() -> (Connection, Value) {
    let config: Value =
        serde_json::from_str(include_str!("fixtures/returns_and_repurchase.json")).unwrap();
    let mut conn = common::database();
    for (part, kind) in [
        ("schemas", DefinitionKind::SourceSchema),
        ("criteria", DefinitionKind::CriteriaSet),
        ("classifications", DefinitionKind::Classification),
    ] {
        for (key, value) in config[part].as_object().unwrap() {
            definition_store::save_draft(&mut conn, LOCAL_USER, kind, key, value, None).unwrap();
        }
    }
    (conn, config["workflow"].clone())
}

fn run(shop: &Shop, change: impl Fn(&mut Value)) -> EditorRun {
    let (mut conn, mut workflow) = ready();
    change(&mut workflow);
    let dir = tempfile::tempdir().unwrap();
    let files = shop.files(dir.path());
    let run = run_draft(&mut conn, &workflow.to_string(), "2026-12-03", &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    run
}

fn findings<'a>(run: &'a EditorRun, code: &str) -> Vec<&'a Finding> {
    run.findings
        .iter()
        .filter(|f| f.evidence["record"] == code)
        .collect()
}

/// What the run says about a return, over every check that read it.
fn verdict(run: &EditorRun, code: &str) -> (Vec<String>, bool) {
    let mut names: Vec<String> = findings(run, code)
        .iter()
        .flat_map(|f| f.evidence["failed_rules"].as_array().unwrap())
        .map(|rule| rule["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names.dedup();
    let unknown = run
        .check_tables
        .iter()
        .flat_map(|t| &t.results)
        .any(|r| r.record_ref["group"][0] == code && r.outcome == Outcome::InsufficientData);
    (names, unknown)
}

fn check(cases: &[Case]) {
    let run = run(&Shop::new(cases), |_| {});
    let judged = |code: &str| {
        run.check_tables
            .iter()
            .flat_map(|t| &t.results)
            .any(|r| r.record_ref["group"][0] == code)
    };
    for c in cases {
        assert!(judged(c.code), "{} reached no check", c.code);
        let (names, unknown) = match &c.wanted {
            Passes => (&[][..], false),
            Fails(names) => (*names, false),
            NotEnoughData => (&[][..], true),
            FailsAndNotEnoughData(names) => (*names, true),
        };
        let wanted: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
        assert_eq!(verdict(&run, c.code), (wanted, unknown), "{}", c.code);
    }
}

/// AC-TH-001.
#[test]
fn the_six_examples_of_the_spec() {
    check(&examples());
}

/// AC-TH-001, AC-TH-002: originals of the day before are found in their own
/// file and are told from those of the same day.
#[test]
fn each_rule_over_two_day_files() {
    check(&rules());
}

/// AC-TH-003: the finding names the return, and its sources are the return,
/// the original order and every other order looked at, by file and row.
#[test]
fn a_finding_lists_every_order_it_looked_at() {
    let cases: Vec<Case> = rules().into_iter().filter(|c| c.code == "R5B").collect();
    let run = run(&Shop::new(&cases), |_| {});
    let found = findings(&run, "R5B");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Error);
    assert!(
        found[0]
            .message
            .starts_with("Không khớp theo quy tắc đã cấu hình"),
        "{}",
        found[0].message
    );
    let sources: Vec<(&str, &Value)> = found[0].evidence["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["file_name"].as_str().unwrap(), &s["rows"]))
        .collect();
    assert_eq!(
        sources,
        [
            ("TRA HANG.xlsx", &json!([2])),
            ("HOA DON 02.12.26.xlsx", &json!([2])),
            ("HOA DON 03.12.26.xlsx", &json!([2, 3])),
        ]
    );
}

/// What the spec leaves open is said to be open, never guessed.
#[test]
fn what_cannot_be_judged_says_so() {
    let mut shop = Shop::new(&[]);
    // No customer code: whether something was bought is not known.
    shop.give_back("KK", "GOC-KK", "", CASH, true);
    shop.order("GOC-KK", DAY_BEFORE, "", CASH);
    // Two returns of one order: no rule yet (Q-44.10).
    for code in ["N1", "N2"] {
        shop.give_back(code, "GOC-N", "KH-N", CASH, true);
    }
    shop.order("GOC-N", SAME_DAY, "KH-N", [1400, 0, 0, 0]);
    // The same when that order is not in the files and something was bought.
    for code in ["M1", "M2"] {
        shop.give_back(code, "GOC-M", "KH-M", CASH, true);
    }
    shop.order("MUA-M", NEAR, "KH-M", [500, 0, 0, 0]);
    // Nothing refunded: outside these rules.
    shop.give_back("K0", "GOC-K0", "KH-K0", CASH, false);
    let run = run(&shop, |_| {});
    assert_eq!(verdict(&run, "KK"), (vec![], true));
    for code in ["N1", "N2", "M1", "M2"] {
        let found = findings(&run, code);
        assert_eq!(found.len(), 1, "{code}");
        assert_eq!(found[0].severity, Severity::Info);
        assert!(found[0].message.starts_with("Dữ liệu chưa đủ để kết luận"));
    }
    assert_eq!(verdict(&run, "K0"), (vec![], false));
    let left_out = &run.branches["hoan"][0];
    assert_eq!(
        (left_out.label.as_str(), left_out.records),
        ("Không hoàn tiền", 1)
    );
}

/// The new order is compared by what it comes to, not by what was paid so
/// far: an unpaid one has none of the refunded method (NV-TH-03).
#[test]
fn an_unpaid_order_is_not_a_smaller_one() {
    let mut shop = Shop::new(&[]);
    shop.give_back("U", "GOC-U", "KH-U", CASH, true);
    shop.order("GOC-U", DAY_BEFORE, "KH-U", CASH);
    shop.order_of(1000, "MUA-U", NEAR, "KH-U", [0; 4]);
    let run = run(&shop, |_| {});
    assert_eq!(verdict(&run, "U"), (vec!["NV-TH-03".to_string()], false));
}

/// AC-DYN-002: the minutes are the user's; no code changes with them.
#[test]
fn wider_minutes_find_more_orders() {
    let cases: Vec<Case> = rules().into_iter().filter(|c| c.code == "R2B").collect();
    let shop = Shop::new(&cases);
    let widened = run(&shop, |workflow| {
        for node in workflow["nodes"].as_array_mut().unwrap() {
            if node["id"] == "mua" {
                node["params"]["link"]["time"]["after_minutes"] = json!(30);
            }
        }
    });
    assert_eq!(
        verdict(&widened, "R2B"),
        (vec!["NV-TH-03".to_string()], false)
    );
}

#[test]
fn the_run_is_stored_and_runs_again() {
    let (mut conn, workflow) = ready();
    let dir = tempfile::tempdir().unwrap();
    let files = Shop::new(&examples()).files(dir.path());
    let key = create_workflow(&conn, LOCAL_USER, "Trả hàng", &workflow.to_string()).unwrap();
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, true).unwrap();
    assert_eq!(run.findings.len(), 2);
    let id: String = conn
        .query_row("SELECT id FROM workflow_run", [], |r| r.get(0))
        .unwrap();
    rerun(&mut conn, &id).unwrap();
}
