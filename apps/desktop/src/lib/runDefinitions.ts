import { createContext, useContext } from "react";

import type { StepDefinitions } from "../types";

/**
 * CR-041: the configurations a stored run read, as they were. Set around the
 * run page; null everywhere else, where steps show the current ones.
 */
export const RunDefinitions = createContext<StepDefinitions | null>(null);

/** `current` with every configuration the run kept in place of today's; the run's come last. */
export function withRunDefinitions(current: StepDefinitions, run: StepDefinitions | null): StepDefinitions {
  if (!run) {
    return current;
  }
  const merge = <T extends { key: string }>(now: T[], then: T[]) => [
    ...now.filter((item) => !then.some((kept) => kept.key === item.key)),
    ...then,
  ];
  return {
    schemas: merge(current.schemas, run.schemas),
    sets: merge(current.sets, run.sets),
    criteria: merge(current.criteria, run.criteria),
    classifications: merge(current.classifications, run.classifications),
  };
}

export const useRunDefinitions = () => useContext(RunDefinitions);
