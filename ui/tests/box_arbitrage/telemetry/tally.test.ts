import { describe, expect, it } from "vitest";
import { failure, group, heldMs, percent, tally } from "../../../src/box_arbitrage/telemetry/tally";
import { tradeCycle } from "../../support/factories";

describe("the trade tally", () => {
  it("rates nothing rather than dividing by zero on an empty day", () => {
    const counts = tally([]);
    expect(counts.successRate).toBeNull();
    expect(counts.completionRate).toBeNull();
    expect(percent(counts.successRate)).toBe("nothing to rate yet");
  });

  it("tells a flat failure from a partial entry and a partial exit", () => {
    expect(failure(tradeCycle({ state: "aborted", established_at_ms: null }))).toBe("failed to execute");
    expect(failure(tradeCycle({ state: "unwound", established_at_ms: null }))).toBe("partial entry");
    expect(failure(tradeCycle({ state: "needs_intervention" }))).toBe("partial exit");
    expect(failure(tradeCycle())).toBeNull();
    expect(group(tradeCycle({ state: "closing" }))).toBe("open");
  });

  it("holds a box from its establishment, not from its intent", () => {
    const cycle = tradeCycle({
      opened_at_ms: 1_000,
      established_at_ms: 4_000,
      closed_at_ms: 64_000,
    });
    expect(heldMs(cycle)).toBe(60_000);
    expect(heldMs(tradeCycle({ closed_at_ms: null }))).toBeNull();
  });

  it("counts cancelled legs and where each trade came from", () => {
    const [order] = tradeCycle().orders;
    if (order === undefined) {
      throw new Error("the fixture carries an order");
    }
    const cancelled = { ...order, status: "cancelled" };
    const counts = tally([
      tradeCycle({ intent: "a", orders: [cancelled, cancelled] }),
      tradeCycle({ intent: "b", symbol: "BANKNIFTY", state: "open", closed_at_ms: null }),
      tradeCycle({ intent: "c", symbol: "BANKNIFTY", state: "open", closed_at_ms: null }),
    ]);
    expect(counts.cancelledLegs).toBe(2);
    expect(counts.underlyings.map((row) => [row.symbol, row.entries, row.settled])).toEqual([
      ["BANKNIFTY", 2, 0],
      ["NIFTY", 1, 1],
    ]);
  });
});
