import { describe, expect, it } from "vitest";

import {
  NODE_HEIGHT,
  NODE_WIDTH,
  edgePath,
  findingsOfStep,
  formatDuration,
  layout,
  skipText,
  stepCodeText,
  stepErrorText,
  triggerLabel,
} from "./workflow";
import type { Finding, WorkflowNode, WorkflowNodeRun } from "../types";

const node = (id: string, x: number | null, y: number | null): WorkflowNode => ({
  id,
  kind: "rule.bc_reconcile",
  label: id,
  description: "",
  isRule: true,
  params: {},
  x,
  y,
});

const step = (overrides: Partial<WorkflowNodeRun>): WorkflowNodeRun => ({
  seq: 0,
  nodeId: "step2_reconcile",
  nodeKind: "rule.bc_reconcile",
  status: "SUCCEEDED",
  skipKind: null,
  skipNode: null,
  errorCode: null,
  recordsIn: 0,
  recordsOut: 0,
  durationMs: 0,
  missingInputs: [],
  ruleCodes: [],
  ...overrides,
});

const finding = (ruleCode: string): Finding => ({
  id: ruleCode,
  status: "OPEN",
  ruleCode,
  severity: "ERROR",
  title: "t",
  message: "m",
  invoiceCode: null,
  dailyRows: [],
  detailRows: [],
  productName: null,
  expected: null,
  actual: null,
  difference: null,
});

describe("layout", () => {
  it("keeps saved positions and frames every step", () => {
    const { boxes, viewBox } = layout({ nodes: [node("a", 0, 200), node("b", 480, 40)] });
    expect(boxes.get("a")).toEqual({ id: "a", x: 0, y: 200 });
    expect(boxes.get("b")).toEqual({ id: "b", x: 480, y: 40 });
    expect(viewBox.x).toBeLessThan(0);
    expect(viewBox.y).toBeLessThan(40);
    expect(viewBox.x + viewBox.width).toBeGreaterThan(480 + NODE_WIDTH);
    expect(viewBox.y + viewBox.height).toBeGreaterThan(200 + NODE_HEIGHT);
  });

  it("puts steps without a position on their own row instead of overlapping", () => {
    const { boxes } = layout({ nodes: [node("a", 0, 100), node("b", null, null), node("c", null, null)] });
    const b = boxes.get("b")!;
    const c = boxes.get("c")!;
    expect(b.y).toBeGreaterThan(100);
    expect(c.y).toBe(b.y);
    expect(c.x - b.x).toBeGreaterThanOrEqual(NODE_WIDTH);
  });

  it("handles an empty definition", () => {
    expect(layout({ nodes: [] }).boxes.size).toBe(0);
  });
});

describe("edgePath", () => {
  it("runs from the right side of the source to the left side of the target", () => {
    const path = edgePath({ id: "a", x: 0, y: 0 }, { id: "b", x: 300, y: 100 });
    expect(path.startsWith(`M ${NODE_WIDTH} ${NODE_HEIGHT / 2} `)).toBe(true);
    expect(path.endsWith(`300 ${100 + NODE_HEIGHT / 2}`)).toBe(true);
  });
});

describe("step wording", () => {
  const labelOf = (id: string) => (id === "daily" ? "Báo cáo cuối ngày" : id);

  it("names the step a skip started from", () => {
    const text = skipText(step({ status: "SKIPPED", skipKind: "UPSTREAM_FAILED", skipNode: "daily" }), labelOf);
    expect(text).toContain("“Báo cáo cuối ngày”");
    expect(text).toContain("lỗi hoặc thiếu dữ liệu");
  });

  it("says a branch not taken is not a problem", () => {
    const text = skipText(step({ status: "SKIPPED", skipKind: "BRANCH_NOT_TAKEN", skipNode: "if" }), labelOf);
    expect(text).toContain("không phải lỗi");
  });

  it("has no skip reason for a step that ran", () => {
    expect(skipText(step({}), labelOf)).toBeNull();
  });

  it("explains known codes and leaves unknown ones as codes", () => {
    expect(stepCodeText("LEDGER_DAY_NOT_IMPORTED")).toBe("Chưa nhập tệp này cho ngày bán");
    expect(stepCodeText("SOMETHING_NEW")).toBeNull();
    expect(stepCodeText("FINDINGS_NOT_STORED")).toContain("Lưu lần đối soát");
    expect(stepCodeText(null)).toBeNull();
  });

  it("says what is wrong with the file it names, also for a code without words", () => {
    expect(stepErrorText({ errorCode: "HEADER_NOT_FOUND", errorFile: "b.xlsx" })).toMatch(/tiêu đề.*Tệp: b\.xlsx/);
    expect(stepErrorText({ errorCode: "NEW_CODE", errorFile: "b.xlsx" })).toBe("Bước dừng ở một tệp. Tệp: b.xlsx");
    expect(stepErrorText({ errorCode: "NEW_CODE" })).toBeNull();
  });

  it("formats durations and triggers", () => {
    expect(formatDuration(0)).toBe("0 ms");
    expect(formatDuration(870)).toBe("870 ms");
    expect(formatDuration(1500)).toBe("1,5 s");
    expect(triggerLabel("manual")).toBe("Bấm chạy");
    expect(triggerLabel("rerun")).toBe("Chạy lại");
  });
});

describe("findingsOfStep", () => {
  const findings = ["DG06", "BC01", "BC05", "NO01", "RT01", "SOURCE_MISSING"].map(finding);

  it("returns the findings with the codes the core reported for the step", () => {
    const codes = findingsOfStep(findings, step({ ruleCodes: ["BC01", "BC05", "NO01"] })).map(
      (item) => item.ruleCode,
    );
    expect(codes).toEqual(["BC01", "BC05", "NO01"]);
  });

  it("returns nothing for a step that produces no findings", () => {
    expect(findingsOfStep(findings, step({ ruleCodes: [] }))).toEqual([]);
  });
});
