import { describe, expect, it } from "vitest";

import { catalog } from "../mockWorkflowEdit";
import { canUseTechnicalView, diffLines, paramValueText, portLabel, problemText, stepName } from "./plainWorkflow";
import type { Side } from "./plainWorkflow";
import type { DefNode, DefinitionDiff } from "./workflowEditor";

const nodes: DefNode[] = [
  { id: "invoices", type: "source.excel", params: { schema: "hdct" } },
  { id: "rec", type: "reconcile.tables", params: {} },
  { id: "save", type: "output.store_run", params: {} },
];

describe("names instead of codes", () => {
  it("names a step by its label", () => {
    expect(stepName(nodes[0]!, catalog)).toBe("Lấy một tệp Excel");
    expect(stepName({ type: "source.excel", params: { file: "invoice_detail" } }, catalog)).toBe("Lấy một tệp Excel · Chi tiết hóa đơn");
    expect(stepName(nodes[2]!, catalog)).not.toContain("store_run");
  });

  it("names a port by the data that travels on it", () => {
    expect(portLabel(nodes[1]!, "left", catalog)).toBe("Bảng từ tệp Excel (bên trái)");
    expect(portLabel(nodes[1]!, "table", catalog)).toBe("Bảng đối soát");
    expect(portLabel(nodes[2]!, "findings", catalog)).toBe("Kết quả đối soát");
    expect(portLabel(nodes[1]!, "zzz", catalog)).toBe("zzz");
  });

  it("reads parameter values in words", () => {
    expect(paramValueText("file", "daily_report")).toBe("Báo cáo cuối ngày");
    expect(paramValueText("min_severity", "WARNING")).toBe("Cảnh báo");
    expect(paramValueText("profile_version", 3)).toBe("phiên bản 3");
    expect(paramValueText("folder", "D:/KiotViet")).toBe("D:/KiotViet");
  });

  it("offers the technical view to owner and admin only", () => {
    const session = (perms: string[]) => ({
      signedIn: true, accountId: "a", displayName: "A", expiresAt: null, mode: "FULL" as const, reason: null, perms,
    });
    expect(canUseTechnicalView(session(["workflow.edit", "settings.edit"]))).toBe(true);
    expect(canUseTechnicalView(session(["workflow.view", "workflow.run", "run.view", "run.export"]))).toBe(false);
    expect(canUseTechnicalView(null)).toBe(false);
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
        message: "Bước “rec” chưa được nối vào cổng “left”.",
        node: "rec",
        edge: null,
      },
      nodes,
      catalog,
    );
    expect(text).toBe("Bước “Đối soát hai bảng” chưa được nối vào cổng “Bảng từ tệp Excel (bên trái)”.");
  });

  it("names a port from the step the message ties it to, not another step with that port", () => {
    const text = problemText(
      {
        code: "EDGE_TYPE_MISMATCH",
        message: "Cạnh 7: cổng “table” của “rec” cho Bảng đối soát, nhưng cổng “findings” của “save” cần Kết quả đối soát.",
        node: null,
        edge: 6,
      },
      nodes,
      catalog,
    );
    expect(text).toContain("cổng “Bảng đối soát” của “Đối soát hai bảng”");
  });

  it("reads a port at the start of a sentence too", () => {
    const text = problemText(
      {
        code: "EDGE_TARGET_SINGLE",
        message: "Cổng “left” của bước “rec” chỉ nhận một cạnh.",
        node: "rec",
        edge: null,
      },
      nodes,
      catalog,
    );
    expect(text).toBe("Cổng “Bảng từ tệp Excel (bên trái)” của bước “Đối soát hai bảng” chỉ nhận một đường nối.");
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
