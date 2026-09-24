import type { TradeCycle } from "../../types/api";

export type Group = "open" | "completed" | "failed";

export type Failure = "failed to execute" | "partial entry" | "partial exit";

const OPEN = new Set(["establishing", "open", "closing"]);

export function group(cycle: TradeCycle): Group {
  if (OPEN.has(cycle.state)) {
    return "open";
  }
  return cycle.state === "closed" ? "completed" : "failed";
}

export function failure(cycle: TradeCycle): Failure | null {
  if (group(cycle) !== "failed") {
    return null;
  }
  if (cycle.state === "aborted") {
    return "failed to execute";
  }
  return cycle.established_at_ms === null ? "partial entry" : "partial exit";
}

export function heldMs(cycle: TradeCycle): number | null {
  if (cycle.established_at_ms === null || cycle.closed_at_ms === null) {
    return null;
  }
  return Math.max(0, cycle.closed_at_ms - cycle.established_at_ms);
}

export interface Underlying {
  symbol: string;
  entries: number;
  settled: number;
}

export interface Tally {
  entries: number;
  established: number;
  settled: number;
  failedToExecute: number;
  partialEntries: number;
  partialExits: number;
  unwound: number;
  open: number;
  cancelledLegs: number;
  successRate: number | null;
  completionRate: number | null;
  underlyings: Underlying[];
}

export function tally(cycles: TradeCycle[]): Tally {
  const bySymbol = new Map<string, Underlying>();
  let established = 0;
  let settled = 0;
  let failedToExecute = 0;
  let partialEntries = 0;
  let partialExits = 0;
  let unwound = 0;
  let open = 0;
  let cancelledLegs = 0;
  for (const cycle of cycles) {
    const row = bySymbol.get(cycle.symbol) ?? { symbol: cycle.symbol, entries: 0, settled: 0 };
    row.entries += 1;
    if (cycle.established_at_ms !== null) {
      established += 1;
    }
    if (cycle.state === "closed") {
      settled += 1;
      row.settled += 1;
    }
    if (cycle.state === "unwound") {
      unwound += 1;
    }
    if (group(cycle) === "open") {
      open += 1;
    }
    switch (failure(cycle)) {
      case "failed to execute":
        failedToExecute += 1;
        break;
      case "partial entry":
        partialEntries += 1;
        break;
      case "partial exit":
        partialExits += 1;
        break;
      case null:
        break;
    }
    cancelledLegs += cycle.orders.filter((order) => order.status === "cancelled").length;
    bySymbol.set(cycle.symbol, row);
  }
  return {
    entries: cycles.length,
    established,
    settled,
    failedToExecute,
    partialEntries,
    partialExits,
    unwound,
    open,
    cancelledLegs,
    successRate: cycles.length === 0 ? null : established / cycles.length,
    completionRate: established === 0 ? null : settled / established,
    underlyings: [...bySymbol.values()].sort(
      (one, two) => two.entries - one.entries || one.symbol.localeCompare(two.symbol),
    ),
  };
}

export function percent(rate: number | null): string {
  return rate === null ? "nothing to rate yet" : `${(rate * 100).toFixed(1)}%`;
}
