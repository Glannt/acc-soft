import { describe, expect, it } from "vitest";

import type { StepDefinitions } from "../types";
import { withRunDefinitions } from "./runDefinitions";

const schema = (key: string, version: number, name: string) =>
  ({ key, version, definition: { name } }) as StepDefinitions["schemas"][number];
const only = (...schemas: StepDefinitions["schemas"]): StepDefinitions => ({ schemas, sets: [], criteria: [], classifications: [] });

describe("withRunDefinitions", () => {
  const current = only(schema("bc", 4, "BC mới"), schema("hdct", 1, "HDCT đã sửa"), schema("hdct", 2, "HDCT v2"));

  it("shows what the run read, not today's content", () => {
    const merged = withRunDefinitions(current, only(schema("hdct", 1, "HDCT lúc chạy")));
    expect(merged.schemas.map((s) => s.definition.name)).toEqual(["BC mới", "HDCT lúc chạy"]);
  });

  it("changes nothing outside a run", () => {
    expect(withRunDefinitions(current, null)).toBe(current);
  });
});
