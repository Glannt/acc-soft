//! FOUND-008 — imports are logged for support without personal data
//! (AGENTS.md §6.3: no customer names, phone numbers or full source rows in
//! ordinary logs; log codes and counts, never cell values or full paths).

mod common;

use std::sync::Mutex;

use common::{Line, database, invoice_workbook};
use import_engine::persist::import_invoice_detail;
use log::{Level, LevelFilter, Log, Metadata, Record};

struct Capture(Mutex<Vec<(Level, String)>>);

impl Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &Record<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((record.level(), record.args().to_string()));
    }
    fn flush(&self) {}
}

static LOGGER: Capture = Capture(Mutex::new(Vec::new()));

fn take() -> Vec<(Level, String)> {
    std::mem::take(&mut *LOGGER.0.lock().unwrap())
}

// One test function: the logger is process-global.
#[test]
fn imports_are_logged_with_codes_and_counts_but_no_personal_data() {
    log::set_logger(&LOGGER).unwrap();
    log::set_max_level(LevelFilter::Trace);

    let dir = tempfile::tempdir().unwrap();
    let dir_text = dir.path().display().to_string();
    let mut conn = database();

    // 1. A successful import.
    let good = invoice_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26.xlsx",
        &[Line {
            code: "HD1",
            time: "2026-12-03 09:15:00",
            amount: 228_000.0,
        }],
    );
    let result = import_invoice_detail(&mut conn, &good).unwrap();
    let logs = take();
    let completed = logs
        .iter()
        .find(|(_, message)| message.starts_with("import completed"))
        .unwrap_or_else(|| panic!("no completion log in {logs:#?}"));
    assert_eq!(completed.0, Level::Info);
    assert!(
        completed.1.contains("type=INVOICE_DETAIL"),
        "{}",
        completed.1
    );
    assert!(
        completed.1.contains("file=\"HOA DON NGAY 3.12.26.xlsx\""),
        "{}",
        completed.1
    );
    assert!(
        completed
            .1
            .contains(&format!("batch={}", result.import_batch_id)),
        "{}",
        completed.1
    );
    assert!(completed.1.contains("records=1"), "{}", completed.1);

    // 2. A refused import whose bad cell holds personal-looking data.
    let leak = "Nguyễn Văn A 0901234567";
    let bad = dir.path().join("HOA DON NGAY 3.12.26 sai.xlsx");
    {
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();
        for (col, header) in [
            "Mã hóa đơn",
            "Thời gian",
            "Khách cần trả",
            "Tên hàng",
            "Số lượng",
        ]
        .iter()
        .enumerate()
        {
            sheet
                .write_string(0, u16::try_from(col).unwrap(), *header)
                .unwrap();
        }
        sheet.write_string(1, 0, "HD2").unwrap();
        sheet.write_string(1, 1, "03/12/2026 10:00").unwrap();
        sheet.write_string(1, 2, leak).unwrap();
        sheet.write_string(1, 3, "Sản phẩm").unwrap();
        sheet.write_number(1, 4, 1.0).unwrap();
        workbook.save(&bad).unwrap();
    }
    import_invoice_detail(&mut conn, &bad).unwrap_err();
    let logs = take();
    let refused = logs
        .iter()
        .find(|(_, message)| message.starts_with("import refused"))
        .unwrap_or_else(|| panic!("no refusal log in {logs:#?}"));
    assert_eq!(refused.0, Level::Warn);
    assert!(
        refused.1.contains("code=IMPORT_VALIDATION_FAILED"),
        "{}",
        refused.1
    );
    assert!(refused.1.contains("errors=1"), "{}", refused.1);
    assert!(refused.1.contains("issues=INVALID_VALUE"), "{}", refused.1);

    // 3. Nothing personal, no cell values and no full paths anywhere.
    for (_, message) in logs.iter().chain(std::iter::once(completed)) {
        assert!(
            !message.contains("Nguyễn"),
            "personal data in log: {message}"
        );
        assert!(
            !message.contains("0901234567"),
            "personal data in log: {message}"
        );
        assert!(!message.contains(&dir_text), "full path in log: {message}");
    }
}
