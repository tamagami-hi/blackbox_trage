import { describe, expect, it } from "vitest";
import { budgetRows, paiseOf, rupeesFrom } from "../../../src/box_arbitrage/panels/BudgetLedger";
import { watcherView } from "../../support/factories";

describe("the authoritative margin ledger", () => {
  it("reads rupee strings to exact paise and back", () => {
    expect(paiseOf("351587.80")).toBe(35_158_780n);
    expect(paiseOf("-0.05")).toBe(-5n);
    expect(paiseOf("1,000.00"), "a grouped figure is not guessed at").toBeNull();
    expect(rupeesFrom(35_158_780n)).toBe("351587.80");
    expect(rupeesFrom(-5n)).toBe("-0.05");
  });

  it("shows the base, what profit and loss moved, and the headroom left", () => {
    const rows = budgetRows(
      watcherView({
        base_budget: "250000.00",
        budget_realised_gains: "101587.80",
        budget_realised_losses: "0.00",
        effective_budget: "351587.80",
        authoritative_budget: "351587.80",
        committed_margin: "133932.88",
      }),
      {
        entered_budget_paise: 25_000_000,
        authoritative_source: "entered_budget",
        increase_with_realised_profit: true,
        decrease_with_realised_loss: false,
        refresh_seconds: 300,
        pad_percent: 100,
      },
    );

    expect(Object.fromEntries(rows)).toEqual({
      "base budget": "250000.00",
      "+ realised profit": "101587.80 · counted",
      "− realised loss": "0.00 · not counted",
      "= effective budget": "351587.80",
      "authoritative margin": "351587.80",
      committed: "133932.88",
      headroom: "217654.92",
    });
  });

  it("never invents headroom when there is no authoritative figure", () => {
    const rows = Object.fromEntries(
      budgetRows(watcherView({ authoritative_budget: null, committed_margin: null }), undefined),
    );
    expect(rows.headroom).toBe("none: without an authoritative figure nothing is admitted");
  });
});
