// The column picker of the criteria editor (WF-075, WF-125): a column and
// the tests its type takes. Rust validates when saving.

import operatorsSeed from "../seeds/operators.json";
import { opOptions, optionsFor } from "./cells";
import type { CellOp, OpOption } from "./cells";
import type { OperatorInfo, SchemaColumn } from "../types";

// shortcut: tests run without the IPC, so they use the catalog copy that
// operators_test.rs keeps equal to the Rust enums; the editor passes the one
// `list_operators` returned.
export const SEED_OPTIONS: OpOption[] = opOptions(operatorsSeed as OperatorInfo[]);

/** The draft fields for a picked column; the test is kept when it still applies. */
export function pickTarget(
  value: string,
  op: CellOp,
  columns: SchemaColumn[],
  options: OpOption[] = SEED_OPTIONS,
): { column: string; op: CellOp } {
  const allowed = optionsFor(columns.find((c) => c.key === value)?.type, options, op);
  return { column: value, op: allowed.some((t) => t.op === op) ? op : (allowed[0]?.op ?? "HAS_VALUE") };
}
