import { describe, expect, it } from "vitest";

import { catalogWithCodes, cleanCode, withCodes } from "./sourceCodes";
import type { WorkflowCatalog } from "../types";

describe("source codes", () => {
  it("fills the marks with the user's codes, the built-in ones otherwise", () => {
    const codes = { INVOICE_DETAIL: "HD", DAILY_SUMMARY: "BC" };
    expect(withCodes("Bước 2 · {HDCT} ↔ {BC}", codes)).toBe("Bước 2 · HD ↔ BC");
    expect(withCodes("Tệp {HDTH}", codes)).toBe("Tệp HDTH");
    expect(withCodes("{XYZ} giữ nguyên", codes)).toBe("{XYZ} giữ nguyên");
  });

  it("fills every label, description and parameter label of the catalog", () => {
    const catalog: WorkflowCatalog = {
      schemaVersion: 1,
      dataTypes: [],
      sourceCodes: { DAILY_SUMMARY: "B", INVOICE_DETAIL: "H", RETURN_DETAIL: "T" },
      nodes: [
        {
          kind: "rule.bc_reconcile",
          label: "{HDCT} ↔ {BC}",
          description: "So {HDCT} với {BC}.",
          excel: null,
          guide: "",
          status: "AVAILABLE",
          inputs: [],
          outputs: [],
          params: [{ name: "p", label: "Cột {HDTH}", kind: { kind: "version" }, required: false }],
        },
      ],
    };
    const [node] = catalogWithCodes(catalog).nodes;
    expect([node.label, node.description, node.params[0].label]).toEqual(["H ↔ B", "So H với B.", "Cột T"]);
  });

  it("cleans a typed code", () => {
    expect(cleanCode(" hđ ct-1 ")).toBe("HDCT1");
    expect(cleanCode("abcdefghijkl")).toBe("ABCDEFGHIJ");
  });
});
