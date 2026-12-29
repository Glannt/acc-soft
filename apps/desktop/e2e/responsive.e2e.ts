import { expect, test, type Page } from "@playwright/test";

// Owner 15/12/2026: every screen fits 1920×1080 at 100 %, 1366×768 and the
// recommended 150 % of 1080p (1280×720 CSS px): nothing spills out of its box
// or past the window, no bar wraps, no dialog runs off the screen.
import { openWorkflowScreen, startEditing } from "./open";

const SIZES: [number, number][] = [
  [1920, 1080],
  [1366, 768],
  [1280, 720],
];

async function probe(page: Page, label: string) {
  await page.waitForTimeout(400);
  const r = await page.evaluate(() => {
    const vw = innerWidth, vh = innerHeight;
    const out: string[] = [];
    if (document.documentElement.scrollWidth > vw + 1) out.push(`page scrolls sideways: ${document.documentElement.scrollWidth}>${vw}`);
    const name = (e: Element) => {
      const el = e as HTMLElement;
      const a = el.getAttribute("aria-label") || el.getAttribute("data-slot") || "";
      return `${el.tagName.toLowerCase()}${el.className && typeof el.className === "string" ? "." + el.className.split(" ").filter(Boolean).slice(0, 3).join(".") : ""}${a ? `[${a}]` : ""} "${(el.innerText || "").trim().slice(0, 30).replace(/\n/g, " ")}"`;
    };
    // Visible elements past the right edge of the window (not inside a scroller).
    const scroller = (e: Element) => {
      for (let p = e.parentElement; p; p = p.parentElement) {
        const s = getComputedStyle(p);
        if (/(auto|scroll|hidden|clip)/.test(s.overflowX)) return p;
      }
      return null;
    };
    const seen = new Set<Element>();
    for (const e of document.querySelectorAll("body *")) {
      const b = e.getBoundingClientRect();
      if (b.width === 0 || b.height === 0) continue;
      const s = getComputedStyle(e);
      if (s.visibility === "hidden" || s.position === "fixed") continue;
      const sc = scroller(e);
      const limit = sc ? sc.getBoundingClientRect().right : vw;
      // Inside a scroller or a clipping frame (the diagram) is on purpose.
      if (b.right > Math.min(limit, vw) + 2 && !sc) {
        if ([...seen].some((x) => x.contains(e))) continue;
        seen.add(e);
        out.push(`past edge ${Math.round(b.right)}>${Math.round(Math.min(limit, vw))}: ${name(e)}`);
      }
    }
    // A child spilling out of its parent's box (parent does not scroll or clip).
    for (const e of document.querySelectorAll('[role=dialog] *, main *, aside *')) {
      const el = e as HTMLElement; const par = el.parentElement; if (!par || !el.offsetWidth) continue;
      const ps = getComputedStyle(par); if (/(auto|scroll|hidden|clip)/.test(ps.overflowX)) continue;
      if (getComputedStyle(el).position === 'absolute' || getComputedStyle(el).position === 'fixed') continue;
      const b = el.getBoundingClientRect(), pb = par.getBoundingClientRect();
      if (pb.width > 0 && b.right > pb.right + 3 && el.tagName !== 'svg' && !el.closest('svg')) {
        if ([...seen].some((x) => x.contains(el) || el.contains(x))) continue; seen.add(el);
        out.push('spills ' + Math.round(b.right - pb.right) + 'px: ' + name(el) + ' in ' + name(par));
      }
    }
    // Text cut off inside buttons / labels / headings.
    for (const e of document.querySelectorAll("button, label, h1, h2, h3, h4, [role=tab], th")) {
      const el = e as HTMLElement;
      if (!el.offsetWidth) continue;
      const s = getComputedStyle(el);
      if (s.textOverflow === "ellipsis" || el.classList.contains("sr-only")) continue;
      if (el.scrollWidth > el.clientWidth + 2 && /(hidden|clip)/.test(s.overflowX)) out.push(`text cut: ${name(el)}`);
    }
    // Dialogs taller or wider than the window.
    for (const d of document.querySelectorAll("[role=dialog]")) {
      const b = d.getBoundingClientRect();
      if (b.bottom > vh + 1 || b.right > vw + 1 || b.top < -1) out.push(`dialog past window ${Math.round(b.width)}x${Math.round(b.height)} @${Math.round(b.top)}: ${name(d)}`);
    }
    // Bars that wrapped to a second line.
    for (const bar of document.querySelectorAll("[aria-label='Quản lý quy trình'], [aria-label='Lưu sơ đồ'], .wf-run-head, .table-tools, .wf-list-head")) {
      const tops = [...bar.children].filter((c) => (c as HTMLElement).offsetHeight > 0).map((c) => Math.round(c.getBoundingClientRect().top));
      if (tops.length && Math.max(...tops) - Math.min(...tops) > 16) out.push(`bar wraps: ${name(bar)}`);
    }
    return out;
  });
  expect(r, `${label} @ ${page.viewportSize()!.width}x${page.viewportSize()!.height}`).toEqual([]);
}

for (const [w, h] of SIZES) {
  test(`responsive ${w}x${h}`, async ({ page }) => {
    test.setTimeout(180_000);
    await page.setViewportSize({ width: w, height: h });
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "Quy trình", exact: true })).toBeVisible();
    await probe(page, "list");
    await page.getByRole("button", { name: "Mở thanh bên" }).click();
    await probe(page, "sheet");
    await page.keyboard.press("Escape");

    await openWorkflowScreen(page, "Đối soát theo đơn (HDCT ↔ BC)");
    await probe(page, "workflow Sơ đồ");
    for (const tab of ["Tổng quan", "Phiên bản", "Lịch sử"]) {
      await page.getByRole("tab", { name: tab }).click();
      await probe(page, `workflow ${tab}`);
    }
    await page.getByRole("button", { name: /^Mở lần chạy/ }).first().click();
    await probe(page, "run page");
    await page.getByRole("button", { name: "← Sơ đồ" }).click();

    await page.getByRole("button", { name: /^Chạy v\d+…$/ }).click();
    await probe(page, "run dialog");
    await page.keyboard.press("Escape");

    await startEditing(page);
    await probe(page, "editor");
    const diagram = page.getByRole("group", { name: "Sơ đồ đang sửa" });
    for (const [step, button] of [
      [/^Lấy một tệp Excel/, "Khai báo cột…"],
      [/^Đối soát/, "Cấu hình đối soát…"],
      [/^Kiểm tra/, "Bộ tiêu chí…"],
      [/^Gom dòng/, null],
    ] as [RegExp, string | null][]) {
      await diagram.getByRole("button", { name: step }).first().click();
      await probe(page, `editor + ${step.source} picked`);
      if (button) {
        await page.getByRole("button", { name: button }).click();
        await probe(page, `dialog ${button}`);
        await page.keyboard.press("Escape");
        await page.waitForTimeout(300);
      }
    }
  });
}
