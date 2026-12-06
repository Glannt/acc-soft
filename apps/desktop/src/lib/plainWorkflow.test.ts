import { describe, expect, it } from "vitest";

import { catalog } from "../mockWorkflowEdit";
import { canUseTechnicalView, diffLines, paramValueText, portLabel, problemText, stepName } from "./plainWorkflow";
import type { Side } from "./plainWorkflow";
import type { DefNode, DefinitionDiff } from "./workflowEditor";

const nodes: DefNode[] = [
  { id: "invoices", type: "source.ledger", params: { file: "invoice_detail" } },
  { id: "dg01_stacked_discount", type: "rule.dg01_stacked_discount", params: {} },
  { id: "save", type: "output.store_run", params: {} },
];

describe("names instead of codes", () => {
  it("names a step by its label and the file it reads", () => {
    expect(stepName(nodes[0]!, catalog)).toBe("Dữ liệu đã nhập · Chi tiết hóa đơn");
    expect(stepName(nodes[2]!, catalog)).not.toContain("store_run");
  });

  it("names a port by the data that travels on it", () => {
    expect(portLabel(nodes[1]!, "invoices", catalog)).toBe("Chi tiết hóa đơn");
    expect(portLabel(nodes[1]!, "findings", catalog)).toBe("Kết quả đối soát");
    expect(portLabel({ type: "source.ledger", params: {} }, "data", catalog)).toBe("Dữ liệu theo loại tệp");
  });

  it("reads parameter values in words", () => {
    expect(paramValueText("file", "daily_report")).toBe("Báo cáo cuối ngày");
    expect(paramValueText("min_severity", "WARNING")).toBe("Cảnh báo");
    expect(paramValueText("profile_version", 3)).toBe("phiên bản 3");
    expect(paramValueText("folder", "D:/KiotViet")).toBe("D:/KiotViet");
  });

  it("offers the technical view through one check (no accounts yet)", () => {
    expect(canUseTechnicalView()).toBe(true);
  });
});

describe("diffLines", () => {
  const side = (name: string): Side => ({
    name,
    stepName: (id) =>
      ({ merge: "Gộp kết quả", save: "Lưu lần đối soát", step2_reconcile: "Bước 2 · Hóa đơn ↔ báo cáo", dg01_stacked_discount: "Không giảm hai lần" })[id] ?? id,
    dataOf: () => "Kết quả đối soát",
  });

  it("writes the comparison as sentences, keeping the codes for the technical view", () => {
    const diff: DefinitionDiff = {
      nameChanged: true,
      descriptionChanged: false,
      added: [],
      removed: ["dg01_stacked_discount"],
      changed: [{ id: "save", fields: ["position"] }],
      edgesAdded: [{ from: { node: "merge", port: "findings" }, to: { node: "save", port: "findings" } }],
      edgesRemoved: [{ from: { node: "step2_reconcile", port: "findings" }, to: { node: "save", port: "findings" } }],
    };
    const lines = diffLines(diff, side("Cũ"), side("Mới"));
    expect(lines.map((line) => `${line.tag} ${line.text}`)).toEqual([
      "Đổi tên “Cũ” thành “Mới”",
      "Bỏ bước Không giảm hai lần",
      "Đổi Lưu lần đối soát: đổi chỗ trên sơ đồ",
      "Nối Gộp kết quả tới Lưu lần đối soát (Kết quả đối soát)",
      "Gỡ nối Bước 2 · Hóa đơn ↔ báo cáo tới Lưu lần đối soát (Kết quả đối soát)",
    ]);
    // No step id or port name in the words; they stay in `code`.
    for (const line of lines) {
      expect(line.text).not.toMatch(/[a-z0-9]+_[a-z0-9_]+|\.findings/);
    }
    expect(lines[3]?.code).toBe("merge.findings → save.findings");
  });
});

describe("problemText", () => {
  it("swaps step ids and port names in a checker message for words", () => {
    const text = problemText(
      {
        code: "WORKFLOW_INPUT_UNCONNECTED",
        message: "Bước “dg01_stacked_discount” chưa được nối vào cổng “invoices”.",
        node: "dg01_stacked_discount",
        edge: null,
      },
      nodes,
      catalog,
    );
    expect(text).toBe("Bước “Bước 1 · Không giảm hai lần” chưa được nối vào cổng “Chi tiết hóa đơn”.");
  });

  it("reads a port at the start of a sentence too", () => {
    const text = problemText(
      {
        code: "EDGE_TARGET_SINGLE",
        message: "Cổng “invoices” của bước “dg01_stacked_discount” chỉ nhận một cạnh.",
        node: "dg01_stacked_discount",
        edge: null,
      },
      nodes,
      catalog,
    );
    expect(text).toBe("Cổng “Chi tiết hóa đơn” của bước “Bước 1 · Không giảm hai lần” chỉ nhận một đường nối.");
  });

  it("calls an edge a connection and leaves unknown words alone", () => {
    const text = problemText(
      { code: "EDGE_PORT_UNKNOWN", message: "Cạnh 3: bước “save” không có cổng “zzz”.", node: null, edge: 3 },
      nodes,
      catalog,
    );
    expect(text).toBe(`Đường nối: bước “${stepName(nodes[2]!, catalog)}” không có cổng “zzz”.`);
  });
});
