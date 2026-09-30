import { describe, expect, it } from "vitest";
import { checkSummary } from "../../../src/box_arbitrage/controls/TariffControls";
import type { ChargeCheck } from "../../../src/types/api";

function check(change: Partial<ChargeCheck>): ChargeCheck {
  return {
    day: "2026-09-30",
    checked_at_ms: Date.UTC(2026, 8, 30, 10, 1, 0),
    live_orders: 8,
    orders_compared: 8,
    orders_waiting: 0,
    heads: [],
    failure: null,
    ...change,
  };
}

describe("the charge check's line", () => {
  it("says what it knows in each state", () => {
    expect(checkSummary(null)).toMatch(/not yet reconciled/);
    expect(checkSummary(check({ live_orders: 0, orders_compared: 0 }))).toMatch(
      /no live order on 2026-09-30.*paper has none/,
    );
    expect(checkSummary(check({ orders_compared: 0, orders_waiting: 8 }))).toMatch(
      /^8 live orders wait for Dhan's Trade History/,
    );
    const partial = checkSummary(check({ orders_compared: 6, orders_waiting: 2 }));
    expect(partial).toMatch(/^6 of 8 live orders on 2026-09-30 compared/);
    expect(partial).toMatch(/2 still wait/);
  });
});
