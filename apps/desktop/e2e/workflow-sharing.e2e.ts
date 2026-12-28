import { expect, test, type Page } from "@playwright/test";
import { openWorkflowScreen } from "./open";

// CR-040 on the browser preview: made-up people, no server.

const toast = (page: Page) => page.locator("[data-sonner-toast]");
const sharing = (page: Page) => page.getByRole("switch", { name: "Cho phép chia sẻ quy trình" });
const openInbox = (page: Page) => page.getByRole("button", { name: /^Được gửi/ }).click();

async function openSend(page: Page) {
  await page.getByRole("button", { name: "Thao tác với quy trình" }).click();
  await page.getByRole("menuitem", { name: "Gửi cho người khác…" }).click();
}

test("the switch is off at first; on shows the code and what is waiting", async ({ page }) => {
  await page.goto("/");
  await openInbox(page);
  await expect(sharing(page)).not.toBeChecked();
  await expect(page.getByText("Cho phép nhận và gửi quy trình từ người khác")).toBeVisible();
  await expect(page.getByLabel("Mã nhận của bạn")).toHaveCount(0);

  await sharing(page).click();
  await expect(page.getByLabel("Mã nhận của bạn")).toHaveValue("K7M2-9QXP");
  await expect(page.getByRole("list", { name: "Quy trình đang chờ" }).getByRole("listitem")).toHaveCount(2);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Được gửi, 2 đang chờ" })).toBeVisible();

  await openInbox(page);
  await sharing(page).click();
  await expect(page.getByLabel("Mã nhận của bạn")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Nhận", exact: true })).toHaveCount(0);
});

test("receiving opens the new workflow; a taken name asks: keep, write over or make a new one", async ({ page }) => {
  const question = page.getByRole("alertdialog");
  const receive = async () => {
    await openInbox(page);
    await page.getByRole("button", { name: "Nhận", exact: true }).first().click();
    await expect(question).toContainText("Đã có quy trình “Đối soát cuối ngày”");
  };
  await page.goto("/");
  await openInbox(page);
  await sharing(page).click();
  await page.getByRole("button", { name: "Nhận", exact: true }).first().click();
  await expect(page.getByRole("heading", { name: "Đối soát cuối ngày", level: 2, exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await expect(page.getByRole("button", { name: "Được gửi, 1 đang chờ" })).toBeVisible();
  await receive();
  await question.getByRole("button", { name: "Đóng" }).click();
  await expect(page.getByRole("list", { name: "Quy trình đang chờ" }).getByRole("listitem")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await receive();
  await question.getByRole("button", { name: "Tạo quy trình mới" }).click();
  await expect(page.getByRole("heading", { name: "Đối soát cuối ngày (2)", level: 2 })).toBeVisible();
});

test("writing over a workflow of the same name makes no second one", async ({ page }) => {
  await page.goto("/");
  await openInbox(page);
  await sharing(page).click();
  await page.getByRole("button", { name: "Nhận", exact: true }).first().click();
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  const cards = page.getByRole("main").getByRole("listitem");
  const before = await cards.count();
  await openInbox(page);
  await page.getByRole("button", { name: "Nhận", exact: true }).first().click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Ghi đè" }).click();
  await expect(toast(page).filter({ hasText: "Đã ghi đè quy trình “Đối soát cuối ngày”" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Đối soát cuối ngày", level: 2, exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();
  await expect(page.getByRole("button", { name: "Được gửi", exact: true })).toBeVisible();
  await expect(cards).toHaveCount(before);
});

// CR-042 §2: the role "account" may only run others' workflows, but a received one is its own.
test("an account edits and renames what it received, without the technical view", async ({ page }) => {
  await page.goto("/?license=account");
  const technical = page.getByRole("button", { name: /^Kỹ thuật/ });
  await page.getByRole("main").getByRole("listitem").first().getByRole("button").click();
  const actions = page.getByRole("button", { name: "Thao tác với quy trình" });
  // Someone else's workflow: only "Luôn lưu khi chạy" can be changed.
  await actions.click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Luôn lưu khi chạy" })).toBeEnabled();
  for (const item of await page.getByRole("menuitem").all()) {
    await expect(item).toBeDisabled();
  }
  await page.keyboard.press("Escape");
  await expect(technical).toHaveCount(0);
  await page.getByRole("button", { name: "Về danh sách quy trình" }).click();

  await openInbox(page);
  await sharing(page).click();
  await page.getByRole("button", { name: "Nhận", exact: true }).first().click();
  await expect(page.getByRole("heading", { name: "Đối soát cuối ngày", level: 2, exact: true })).toBeVisible();
  await actions.click();
  await expect(page.getByRole("menuitem", { name: "Đổi tên…" })).toBeEnabled();
  await page.getByRole("menuitem", { name: "Sửa", exact: true }).click();
  await expect(page.getByRole("group", { name: "Sơ đồ đang sửa" })).toBeVisible();
  await expect(technical).toHaveCount(0);
  await page.getByRole("button", { name: "Thao tác với bản đang sửa" }).click();
  await expect(page.getByRole("menuitem", { name: "Lưu", exact: true })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /phiên bản mới/ })).toHaveCount(0);
});

test("ignoring asks first, then removes the item", async ({ page }) => {
  await page.goto("/");
  await openInbox(page);
  await sharing(page).click();
  const items = page.getByRole("list", { name: "Quy trình đang chờ" }).getByRole("listitem");
  await items.first().getByRole("button", { name: "Bỏ qua" }).click();
  const question = page.getByRole("alertdialog");
  await question.getByRole("button", { name: "Đóng" }).click();
  await expect(items).toHaveCount(2);
  await items.first().getByRole("button", { name: "Bỏ qua" }).click();
  await question.getByRole("button", { name: "Bỏ qua" }).click();
  await expect(items).toHaveCount(1);
  await expect(items).toContainText("Lan gửi");
});

test("sending: switch first, review the texts, find the person, send", async ({ page }) => {
  await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
  await openSend(page);
  await expect(page.getByLabel("Mã nhận của người nhận")).toHaveCount(0);
  await sharing(page).click();

  await expect(page.getByText("Đừng gửi nếu có tên khách")).toBeVisible();
  await expect(page.getByRole("region", { name: "Danh sách chữ sẽ được gửi" }).getByRole("listitem")).not.toHaveCount(0);
  const code = page.getByLabel("Mã nhận của người nhận");
  const send = page.getByRole("button", { name: /^Gửi/ });
  const find = page.getByRole("button", { name: "Tìm", exact: true });
  await expect(send).toBeDisabled();

  await code.fill("AAAA-AAAA");
  await find.click();
  await expect(page.getByText("Không có mã nhận này.")).toBeVisible();
  await expect(send).toBeDisabled();
  await code.fill("K7M2-9QXP");
  await find.click();
  await expect(page.getByText("Đây là mã nhận của chính bạn.")).toBeVisible();

  await code.fill("QH4T-8WNC");
  await find.click();
  await expect(page.getByText("Hoa · QH4T-8WNC")).toBeVisible();
  await expect(send).toBeEnabled();
  // Another code, even of someone with the same name, must be looked up again.
  await code.fill("R3VD-6JKF");
  await expect(send).toBeDisabled();
  await find.click();
  await expect(page.getByText("Hoa · R3VD-6JKF")).toBeVisible();
  await send.click();
  await expect(toast(page)).toContainText("Đã gửi cho Hoa");
  await expect(code).toHaveValue("");
  await expect(send).toBeDisabled();
});

test("without a network: the reason and a retry, the list still works", async ({ page }) => {
  await page.goto("/?sharing=offline");
  await expect(page.getByRole("main").getByRole("listitem").first()).toBeVisible();
  await expect(toast(page)).toHaveCount(0);
  await openInbox(page);
  await expect(page.getByRole("alert")).toContainText("Không kết nối được máy chủ");
  await expect(page.getByRole("button", { name: "Thử lại" })).toBeVisible();
});
