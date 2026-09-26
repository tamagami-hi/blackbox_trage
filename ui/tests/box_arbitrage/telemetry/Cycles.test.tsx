import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { CompletedTrades } from "../../../src/box_arbitrage/telemetry/Cycles";
import { tradeCycle } from "../../support/factories";

describe("the completed trades table", () => {
  it("lists the most recently closed trade first", () => {
    const earlier = tradeCycle({
      intent: "2026-09-26-000001",
      state: "closed",
      opened_at_ms: 1_790_000_000_000,
      closed_at_ms: 1_790_000_060_000,
    });
    const later = tradeCycle({
      intent: "2026-09-26-000002",
      state: "closed",
      opened_at_ms: 1_789_999_000_000,
      closed_at_ms: 1_790_000_900_000,
    });
    render(<CompletedTrades cycles={[earlier, later]} />);

    const order = screen
      .getAllByLabelText(/^details for /)
      .map((button) => button.getAttribute("aria-label"));
    expect(
      order,
      "the trade that closed last is on top even though it opened first",
    ).toEqual(["details for 2026-09-26-000002", "details for 2026-09-26-000001"]);
  });
});
