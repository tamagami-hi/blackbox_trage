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

  it("shows every figure and the last disagreement in its own group", () => {
    render(
      <QuoteAgreement
        quote={atQuote({
          compared: 40,
          touch_agreed: 38,
          touch_agreed_percent: "95.0",
          five_agreed: 31,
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
    expect(screen.getByText("38 (95.0%)")).toBeTruthy();
    expect(screen.getByText("20-level passed, quote refused")).toBeTruthy();
    expect(
      screen.getByText(
        /51382 at .*: quote 100.25 \/ 100.30, 20-level 100.20 \/ empty/,
      ),
    ).toBeTruthy();
  });
});
