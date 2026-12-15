// CR-033: library criteria copied into a set, and nested rules.
import { describe, expect, it } from "vitest";

import {
  emptyConditionalDraft,
  moveRule,
  moveRuleTo,
  ruleTree,
  removeRule,
  ruleAndParents,
  withoutUnusedCopies,
  fromConditionalDefinition,
  nestedIds,
  nestingProblems,
  newRuleItem,
  toConditionalDefinition,
  withLibraryCriterion,
  withOwnCriterion,
  criterionItem,
} from "./conditionalDraft";
import type { CriterionDefinition } from "../types";

const sale: CriterionDefinition = {
  id: "sale",
  label: "Tên có SALE",
  column: "name",
  test: { op: "CONTAINS_KEYWORD", keywords: ["SALE"] } as CriterionDefinition["test"],
  on_missing: "UNKNOWN",
};

describe("CR-033 library criteria", () => {
  it("copies a library criterion once and keeps its key on save", () => {
    let draft = { ...emptyConditionalDraft(), name: "Bộ" };
    const [once, id] = withLibraryCriterion(draft, "sale", sale);
    const [twice, again] = withLibraryCriterion(once, "sale", sale);
    expect(again).toBe(id);
    expect(twice.criteria).toHaveLength(1);
    draft = { ...twice, rules: [{ ...newRuleItem(twice), name: "R", severity: "WARNING" }] };
    const stored = toConditionalDefinition(draft);
    expect(stored.criteria[0].lib).toBe("sale");
    expect(fromConditionalDefinition("k", stored).criteria[0].lib).toBe("sale");
  });

  it("copies another set's criterion in once, as its own", () => {
    const item = { ...criterionItem(sale), lib: "" };
    const [once, id] = withOwnCriterion(emptyConditionalDraft(), item);
    const [twice, again] = withOwnCriterion(once, { ...item, id: "other" });
    expect(again).toBe(id);
    expect(twice.criteria).toHaveLength(1);
    expect(twice.criteria[0].lib).toBe("");
  });

  it("keeps nested rules and lists only top-level ones as such", () => {
    const base = { ...emptyConditionalDraft(), name: "Bộ" };
    const parent = { ...newRuleItem(base), id: "r1", name: "P", then: [], thenRules: ["r2"], severity: "WARNING" as const };
    const child = { ...newRuleItem(base), id: "r2", name: "C", severity: "WARNING" as const };
    const draft = { ...base, rules: [parent, child] };
    expect([...nestedIds(draft.rules)]).toEqual(["r2"]);
    const stored = toConditionalDefinition(draft);
    const rules = stored.combination.kind === "CONDITIONAL" ? stored.combination.rules : [];
    expect(rules[0].then_rules).toEqual(["r2"]);
    expect(rules[1].then_rules).toBeUndefined();
    expect(fromConditionalDefinition("k", stored).rules[0].thenRules).toEqual(["r2"]);
  });

  it("refuses loops and double nesting", () => {
    const base = emptyConditionalDraft();
    const rule = (id: string, thenRules: string[]) => ({ ...newRuleItem(base), id, name: id, thenRules });
    expect(nestingProblems([rule("a", ["b"]), rule("b", ["a"])]).join()).toContain("lồng vòng");
    expect(nestingProblems([rule("a", ["c"]), rule("b", ["c"]), rule("c", [])]).join()).toContain("một nơi");
    expect(nestingProblems([rule("a", ["b"]), rule("b", [])])).toEqual([]);
  });
});

describe("CR-033 rule list helpers", () => {
  const base = emptyConditionalDraft();
  const rule = (id: string, thenRules: string[] = []) => ({ ...newRuleItem(base), id, name: id, thenRules });

  it("removing a parent makes its children top-level", () => {
    const draft = { ...base, rules: [rule("a", ["b"]), rule("b")] };
    const next = removeRule(draft, "a");
    expect(next.rules.map((r) => r.id)).toEqual(["b"]);
    expect(nestedIds(next.rules).size).toBe(0);
  });

  it("finds a rule's parents and moves a rule among its own list only", () => {
    const draft = { ...base, rules: [rule("a", ["b"]), rule("b", ["c"]), rule("c"), rule("d")] };
    expect([...ruleAndParents(draft.rules, "c")].sort()).toEqual(["a", "b", "c"]);
    const top = (d: typeof draft) => ruleTree(d.rules).filter((x) => x.depth === 0).map((x) => x.rule.id);
    expect(top(moveRule(draft, "d", -1))).toEqual(["d", "a"]);
    expect(moveRule(draft, "a", -1)).toBe(draft);
    // Not across levels: a nested rule cannot take a top-level rule's place.
    expect(moveRuleTo(draft, "c", "d")).toBe(draft);
  });

  it("lists each rule under the rule it is nested in, numbered", () => {
    const parent = { ...rule("a", ["c"]), elseRules: ["b"] };
    const draft = { ...base, rules: [rule("b"), rule("d"), parent, rule("c")] };
    expect(ruleTree(draft.rules).map((x) => `${x.number} ${x.rule.id}`)).toEqual(["1 d", "2 a", "2.1 c", "2.2 b"]);
    const swapped = moveRuleTo({ ...draft, rules: [...draft.rules.slice(0, 2), { ...parent, thenRules: ["c", "x"] }, rule("c"), rule("x")] }, "x", "c");
    expect(swapped.rules.find((r) => r.id === "a")?.thenRules).toEqual(["x", "c"]);
  });

  it("drops library copies no rule uses", () => {
    const [withCopy] = withLibraryCriterion(base, "sale", sale);
    const own = { ...withCopy.criteria[0], id: "c9", lib: "" };
    const draft = { ...withCopy, criteria: [...withCopy.criteria, own] };
    expect(withoutUnusedCopies(draft).criteria.map((c) => c.id)).toEqual(["c9"]);
  });
});
