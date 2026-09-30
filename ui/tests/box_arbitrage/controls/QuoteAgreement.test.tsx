import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { QuoteAgreement } from "../../../src/box_arbitrage/controls/QuoteAgreement";
import { atQuote } from "../../support/factories";

function groupOf(text: string): string | null | undefined {
  return screen.getByText(text).closest(".group")?.querySelector(".group-label")
    ?.textContent;
}

describe("the 20-level book at Dhan's quote", () => {
  it("says why before any quote call has covered a 20-level book, never zeros", () => {
    render(<QuoteAgreement quote={atQuote()} />);
    expect(groupOf("no quote call has covered a 20-level book yet")).toBe(
      "20-level book at Dhan's quote",
    );
    expect(screen.queryByText("contracts compared")).toBeNull();
  });

  it("shows the gaps, the verdicts and the last touch apart in its own group", () => {
    render(
      <QuoteAgreement
        quote={atQuote({
          compared: 40,
          touch_gap: { p50: "₹0.05", p90: "₹0.40", samples: 80 },
          net_gap: { p50: "-₹2.50", p90: "₹10.00", samples: 7 },
          deep_age_ms: { p50: 3, p90: 12, samples: 40 },
          both_passed: 5,
          both_refused: 2,
          deep_passed_quote_refused: 1,
          deep_refused_quote_passed: 0,
          not_comparable: 4,
          last_disagreement: {
            security_id: 51382,
            quote_bid: "100.25",
            quote_ask: "100.30",
            deep_bid: "100.20",
            deep_ask: null,
            at_ms: 1_790_000_000_000,
          },
        })}
      />,
    );
    expect(groupOf("contracts compared")).toBe("20-level book at Dhan's quote");
    expect(screen.getByText("median ₹0.05 · 90th ₹0.40 · 80 sides")).toBeTruthy();
    expect(screen.getByText("median -₹2.50 · 90th ₹10.00 · 7 entries")).toBeTruthy();
    expect(screen.getByText("median 3 ms · 90th 12 ms")).toBeTruthy();
    expect(screen.getByText("20-level passed, quote refused")).toBeTruthy();
    expect(
      screen.getByText(
        /51382 at .*: quote 100.25 \/ 100.30, 20-level 100.20 \/ empty/,
      ),
    ).toBeTruthy();
  });
});
