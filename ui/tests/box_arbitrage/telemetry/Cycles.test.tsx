import { describe, expect, it } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { CompletedTrades, OpenTrades } from "../../../src/box_arbitrage/telemetry/Cycles";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { boxMark, marksView, snapshot, tradeCycle, watcherView } from "../../support/factories";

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

describe("an open trade's detail", () => {
  it("says how close the box is to exiting, from its mark on this pass", () => {
    resetEngine();
    const open = tradeCycle({ intent: "2026-09-26-000003", state: "open" });
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({
            configured: true,
            marks: marksView({
              priced: 1,
              rows: [
                boxMark({
                  intent: open.intent,
                  closing_credit: "49610.25",
                  profit_target: "912.40",
                  convergence_threshold: "321.75",
                  minimum_exit_net: "101.10",
                }),
              ],
            }),
          }),
        }),
      });
    });
    render(<OpenTrades cycles={[open]} />);
    expect(screen.queryByText("How close it is to exiting")).toBeNull();

    fireEvent.click(screen.getByLabelText(`details for ${open.intent}`));

    expect(screen.getByText("How close it is to exiting")).toBeInTheDocument();
    expect(screen.getByText("closing credit now").nextSibling).toHaveTextContent("49610.25");
    expect(screen.getByText("profit target").nextSibling).toHaveTextContent("912.40");
    expect(screen.getByText("convergence threshold").nextSibling).toHaveTextContent("321.75");
    expect(screen.getByText("minimum exit net").nextSibling).toHaveTextContent("101.10");
  });
});

describe("the trade tables' height (the operator, 2026-10-01)", () => {
  it("shows fifteen rows, and grows while a trade's detail is open so it opens below in full", () => {
    const cycle = tradeCycle({ intent: "2026-10-01-000001", state: "closed", closed_at_ms: 1 });
    render(<CompletedTrades cycles={[cycle]} />);
    const scroller = screen.getByRole("table").parentElement as HTMLElement;
    expect(scroller).toHaveAttribute("data-visible-rows", "15");
    expect(scroller).toHaveAttribute("data-grown", "false");

    fireEvent.click(screen.getByLabelText(`details for ${cycle.intent}`));
    expect(scroller).toHaveAttribute("data-grown", "true");

    fireEvent.click(screen.getByLabelText(`details for ${cycle.intent}`));
    expect(scroller).toHaveAttribute("data-grown", "false");
  });
});
