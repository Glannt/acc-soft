import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen, startEditing } from "./open";

// CMB-003 (CR-047 §2.2–2.4): Lấy cả thư mục, Gộp các tệp and picking a file for
// an order that differs. Which orders differ is the Rust core's; these are samples.

const NAME = "Gộp thư mục";
const run = (page: Page) => page.getByRole("dialog").filter({ hasText: "Chạy quy trình" });
const shot = async (page: Page, name: string) => {
  if (process.env.SHOTS) {
    await page.waitForTimeout(350);
    await page.screenshot({ path: `${process.env.SHOTS}/${name}.png` });
  }
};

/** A workflow start → files → combine in the preview's own store, opened from the list. */
async function openCombine(page: Page, params: Record<string, unknown> = { date_column: "time", duplicate_key: ["code"] }) {
  await openWorkflowScreen(page);
  await page.evaluate(
    async ([name, combine]) => {
      const mock = await import(/* @vite-ignore */ "/src/mockWorkflowEdit.ts" as string);
      const column = (key: string, label: string, type: string) => ({ key, label, type, required: false });
      await mock.saveSourceSchema(
        "hd_thu",
        {
          name: "Hóa đơn thử",
          code: "HDT",
          sheet: { kind: "FIRST" },
          layout: { kind: "HEADER", header_row: null },
          columns: [column("code", "Mã đơn", "CODE"), column("time", "Thời gian", "DATE_TIME"), column("amount", "Thành tiền", "MONEY")],
        },
        null,
      );
      const edge = (from: string, port: string, to: string, input: string) => ({ from: { node: from, port }, to: { node: to, port: input } });
      await mock.createWorkflow(name, {
        schema_version: 1,
        name,
        nodes: [
          { id: "start", type: "trigger.manual", params: {}, position: { x: 0, y: 0 } },
          { id: "tep", type: "source.files", params: { schema: "hd_thu" }, position: { x: 220, y: 0 } },
          { id: "gop", type: "table.combine", params: combine, position: { x: 440, y: 0 } },
        ],
        edges: [edge("start", "start", "tep", "start"), edge("tep", "files", "gop", "files")],
      });
    },
    [NAME, params] as const,
  );
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await page.getByRole("listitem", { name: NAME, exact: true }).getByRole("button").first().click();
  await expect(page.getByRole("group", { name: "Quản lý quy trình" })).toBeVisible();
}

async function pickFolder(page: Page) {
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  await run(page).getByRole("button", { name: "Chọn thư mục…" }).click();
  // Nothing is opened until asked.
  await expect(run(page).getByRole("table", { name: /^Các tệp của/ })).toHaveCount(0);
  await run(page).getByRole("button", { name: "Kiểm tra tệp" }).click();
  await expect(run(page).getByRole("table", { name: /^Các tệp của/ })).toBeVisible();
}

test("Gộp các tệp: the day and up to three columns that tell an order", async ({ page }) => {
  await openCombine(page, {});
  await startEditing(page);
  await page.getByRole("group", { name: "Sơ đồ đang sửa" }).getByRole("button", { name: /^Gộp các tệp/ }).click();
  const inspector = page.getByRole("complementary", { name: "Thuộc tính" });
  await inspector.getByLabel("Cột ngày *").click();
  await expect(page.getByRole("listbox").getByRole("option")).toHaveText(["Chọn cột…", "Thời gian"]);
  await page.getByRole("listbox").getByRole("option", { name: "Thời gian" }).click();
  const keys = inspector.getByRole("group", { name: "Nhận ra đơn trùng theo" });
  await keys.getByRole("checkbox", { name: "Mã đơn" }).click();
  await expect(keys.getByRole("checkbox", { name: "Mã đơn" })).toBeChecked();
  // Money tells no order.
  await expect(keys.getByRole("checkbox", { name: "Thành tiền" })).toHaveCount(0);
  await expect(inspector.getByText("Khác nội dung: dừng để bạn chọn tệp.")).toBeVisible();
  await shot(page, "gop-1-cau-hinh");
});

test("a file of another kind is left out by itself and does not stop the run", async ({ page }) => {
  await openCombine(page);
  await pickFolder(page);
  const dialog = run(page);
  const go = dialog.getByRole("button", { name: "Chạy", exact: true });
  const other = dialog.getByRole("checkbox", { name: "Đọc EndOfDayDocument.xlsx" });
  await expect(other).not.toBeChecked();
  await expect(go).toBeEnabled();
  await shot(page, "gop-2-tep-loi");
  // Asked for all the same: the run could only fail.
  await other.click();
  await expect(dialog.getByText("Không đọc được EndOfDayDocument.xlsx. Bỏ chọn tệp đó hoặc sửa rồi chọn lại thư mục.")).toBeVisible();
  await expect(go).toBeDisabled();
  await other.click();
  await expect(go).toBeEnabled();
  await expect(dialog.getByText("4/5 tệp đọc được · 01/12/2026 – 03/12/2026 · 160 dòng")).toBeVisible();
  // By name: the others are not read, and the text decides, not their boxes.
  await dialog.getByLabel("Chỉ đọc tệp có tên chứa").fill("2.12");
  await expect(dialog.getByRole("checkbox", { name: "Đọc mau 1.12.2026.xlsx" })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Đọc mau 1.12.2026.xlsx" })).toBeDisabled();
  await expect(dialog.getByText("1/5 tệp đọc được · 02/12/2026 – 02/12/2026 · 40 dòng")).toBeVisible();
});

test("an order that differs: nothing runs until a file is picked for each", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("acc-soft.mock.conflicts", "1"));
  await openCombine(page);
  await pickFolder(page);
  const dialog = run(page);
  await dialog.getByRole("button", { name: "Chạy", exact: true }).click();

  const choose = page.getByRole("dialog", { name: "Chọn tệp cho đơn trùng khác nội dung" });
  await expect(choose.getByText("2 đơn có ở nhiều tệp nhưng khác nội dung. Chọn tệp để dùng cho mỗi đơn.")).toBeVisible();
  const go = choose.getByRole("button", { name: "Dùng tệp đã chọn và chạy" });
  await expect(choose.getByText("Đã chọn 0/2")).toBeVisible();
  await expect(choose.getByRole("radio", { checked: true })).toHaveCount(0);
  await expect(go).toBeDisabled();
  const first = choose.getByRole("group", { name: "HD900012" });
  await expect(first.getByRole("columnheader", { name: "≠ Thành tiền" })).toHaveCount(2);
  await expect(first.getByRole("columnheader", { name: "Thời gian" })).toHaveCount(0);
  await first.getByRole("button", { name: "Xem cả đơn" }).click();
  await expect(first.getByRole("columnheader", { name: "Thời gian" })).toHaveCount(2);
  await first.getByRole("radio", { name: /HD-C\.xlsx/ }).check();
  await expect(choose.getByText("Đã chọn 1/2")).toBeVisible();
  await shot(page, "gop-3-chon-tep");

  // Back to the run dialog: the folder is still there, nothing has run.
  await choose.getByRole("button", { name: "Quay lại", exact: true }).click();
  await expect(dialog.getByText("Tháng 12 · 5 tệp")).toBeVisible();
  await dialog.getByRole("button", { name: "Chọn tệp…" }).click();
  await choose.getByRole("group", { name: "HD900012" }).getByRole("radio", { name: /HD-C\.xlsx/ }).check();
  await choose.getByRole("button", { name: "Dùng tệp này cho các đơn còn lại" }).click();
  await expect(choose.getByText("Đã chọn 2/2")).toBeVisible();
  await go.click();

  await expect(choose).toHaveCount(0);
  const did = dialog.getByRole("list", { name: "Gộp các tệp" });
  await expect(did.getByRole("listitem")).toHaveText([
    "Đọc 2 tệp · Bỏ 17 đơn trùng · 0 đơn trùng chưa xử lý",
    "HD900012: bạn chọn HD-C.xlsx",
    "HD900013: bạn chọn HD-C.xlsx",
  ]);
  await expect(dialog.getByText("2/2 đơn trùng khác nội dung đã chọn tệp.")).toBeVisible();
  await shot(page, "gop-4-ket-qua");

  // Other files, other orders: the choices do not outlive them.
  await dialog.getByRole("checkbox", { name: "Đọc mau 1.12.2026.xlsx" }).click();
  await expect(dialog.getByText(/đơn trùng khác nội dung đã chọn tệp/)).toHaveCount(0);
});

test("two Lọc dòng steps: each its own days, the run is filed under the latest", async ({ page }) => {
  await page.clock.setFixedTime("2026-12-28T03:00:00Z");
  await openCombine(page);
  await page.evaluate(async (name) => {
    const mock = await import(/* @vite-ignore */ "/src/mockWorkflowEdit.ts" as string);
    const edge = (from: string, port: string, to: string, input: string) => ({ from: { node: from, port }, to: { node: to, port: input } });
    const filter = (id: string, y: number) => ({
      id, type: "table.filter", params: { columns: ["code", "ngay_giao_dich"], range_column: "ngay_giao_dich" }, position: { x: 660, y },
    });
    await mock.createWorkflow(name, {
      schema_version: 1,
      name,
      nodes: [
        { id: "start", type: "trigger.manual", params: {}, position: { x: 0, y: 0 } },
        { id: "tep", type: "source.files", params: { schema: "hd_thu" }, position: { x: 220, y: 0 } },
        { id: "gop", type: "table.combine", params: { date_column: "time", duplicate_key: ["code"] }, position: { x: 440, y: 0 } },
        filter("hd", 0),
        filter("th", 160),
      ],
      edges: [edge("start", "start", "tep", "start"), edge("tep", "files", "gop", "files"), edge("gop", "table", "hd", "table"), edge("gop", "table", "th", "table")],
    });
  }, "Hai khoảng ngày");
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await page.getByRole("listitem", { name: "Hai khoảng ngày", exact: true }).getByRole("button").first().click();
  await pickFolder(page);
  const dialog = run(page);
  const go = dialog.getByRole("button", { name: "Chạy", exact: true });
  await expect(go).toBeDisabled();
  const pick = async (step: string, label: string, day: string) => {
    await dialog.getByRole("region", { name: `Khoảng ngày của ${step}` }).getByRole("button", { name: label }).click();
    await page.getByRole("grid").locator(`td[data-day="${day}"] button`).click();
    // It fades out: the next one must be alone.
    await expect(page.getByRole("grid")).toHaveCount(0);
  };
  await pick("Lọc dòng · Hóa đơn thử (1)", "Từ ngày", "2026-12-10");
  await pick("Lọc dòng · Hóa đơn thử (1)", "Đến ngày", "2026-12-05");
  await expect(dialog.getByText("Từ ngày đang sau Đến ngày.")).toBeVisible();
  await pick("Lọc dòng · Hóa đơn thử (1)", "Đến ngày", "2026-12-31");
  await pick("Lọc dòng · Hóa đơn thử (2)", "Từ ngày", "2026-12-01");
  await expect(go).toBeDisabled();
  await pick("Lọc dòng · Hóa đơn thử (2)", "Đến ngày", "2026-12-20");
  await expect(dialog.getByRole("region", { name: "Khoảng ngày của Lọc dòng · Hóa đơn thử (1)" })).toContainText("31/12/2026");
  await expect(dialog.getByText("Lần chạy được ghi vào ngày 31/12/2026.")).toBeVisible();
  await expect(dialog.getByText("Ngày bán", { exact: true })).toHaveCount(0);
  await shot(page, "loc-1-khoang-ngay");
  await go.click();
  await expect(dialog.getByText(/^Lọc dòng · Hóa đơn thử \(1\): 10\/12\/2026 – 31\/12\/2026 · 3 dòng ngoài khoảng ngày\. · .*tới 30\/12\/2026/)).toBeVisible();
  await expect(dialog.getByText(/^Lọc dòng · Hóa đơn thử \(2\): 01\/12\/2026 – 20\/12\/2026 · 3 dòng ngoài khoảng ngày\.$/)).toBeVisible();
});

test("Chạy without a check: the files are read first, the run is filed under their last day", async ({ page }) => {
  await openCombine(page);
  await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
  const dialog = run(page);
  await dialog.getByRole("button", { name: "Chọn thư mục…" }).click();
  await dialog.getByRole("button", { name: "Chạy", exact: true }).click();
  await expect(dialog.getByText("Lần chạy được ghi vào ngày 03/12/2026.")).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Kết quả trên sơ đồ" })).toBeVisible();
  // Checked again: the same files, so the result stays.
  await dialog.getByRole("checkbox", { name: "Đọc mau 1.12.2026.xlsx" }).click();
  await dialog.getByRole("button", { name: "Kiểm tra tệp" }).click();
  await expect(dialog.getByRole("checkbox", { name: "Đọc mau 1.12.2026.xlsx" })).not.toBeChecked();
});
