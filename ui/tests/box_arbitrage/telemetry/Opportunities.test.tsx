import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Opportunities } from "../../../src/box_arbitrage/telemetry/Opportunities";
import { opportunitiesView, opportunityRow } from "../../support/factories";

describe("the opportunity table", () => {
  it("counts near boxes apart from qualifying ones and shows each row's share of its gate", () => {
    render(
      <Opportunities
        view={opportunitiesView({
          qualifying: 1,
          near: 1,
          pass_at_ms: 0,
          rows: [
            opportunityRow({ symbol: "NIFTY", share_of_gate_percent: 130 }),
            opportunityRow({
              symbol: "PAYTM",
              status: "near",
              qualified: 0,
              share_of_gate_percent: 90,
            }),
          ],
        })}
        today
      />,
    );

    expect(screen.getByText("1 qualifying, 1 near on the latest pass")).toBeInTheDocument();
    expect(screen.getByText("130%")).toBeInTheDocument();
    expect(screen.getByText("90%")).toBeInTheDocument();
    expect(screen.getByText("near")).toBeInTheDocument();
  });
});
