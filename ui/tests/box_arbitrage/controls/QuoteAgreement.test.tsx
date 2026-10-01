import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { QuoteAgreement } from "../../../src/box_arbitrage/controls/QuoteAgreement";
import { atQuote } from "../../support/factories";

function cardOf(text: string): string | null | undefined {
  return screen.getByText(text).closest(".eval-card")?.querySelector("h3")?.textContent;
}

function valueOf(label: string): string | null | undefined {
  return screen.getByText(label).nextSibling?.textContent;
}

describe("the 20-level book at Dhan's quote", () => {
  it("says why before any quote call has covered a 20-level book, never zeros", () => {
    render(<QuoteAgreement quote={atQuote()} />);
    expect(cardOf("no quote call has covered a 20-level book yet")).toBe(
      "20-level vs Dhan's quote",
    );
    expect(screen.queryByText("compared")).toBeNull();
  });

  it("shows the gaps, the verdicts and the last touch apart in its own card", () => {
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
    expect(cardOf("compared")).toBe("20-level vs Dhan's quote");
    expect(valueOf("compared")).toBe("40");
    expect(valueOf("touch gap")).toBe("₹0.05 · 90th ₹0.40");
    expect(valueOf("net gap")).toBe("-₹2.50 · 90th ₹10.00");
    expect(valueOf("book age")).toBe("3 ms · 90th 12 ms");
    expect(valueOf("both: pass · refuse")).toBe("5 · 2");
    expect(valueOf("one side: 20-level · quote")).toBe("1 · 0");
    expect(valueOf("no four 20-level books")).toBe("4");
    expect(
      screen.getByText(
        /51382 at .*: quote 100.25 \/ 100.30, 20-level 100.20 \/ empty/,
      ),
    ).toBeTruthy();
  });
});
