import { afterEach, describe, expect, it } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import { OpenTrades } from "../../../src/box_arbitrage/telemetry/Cycles";
import { RunningTotals, runningRows, staleNote } from "../../../src/box_arbitrage/telemetry/Running";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import {
  boxMark,
  executionView,
  marksView,
  modeView,
  snapshot,
  tradeCycle,
  watcherView,
} from "../../support/factories";

afterEach(() => {
  resetEngine();
});

function published(marks: ReturnType<typeof marksView>, paper: string | null, live: string | null) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        watcher: watcherView({ marks }),
        execution: executionView({
          paper: modeView({ realised_net: paper }),
          live: modeView({ realised_net: live }),
        }),
      }),
      feedAgeMs: 120,
      feedSilenceLimitMs: 40_000,
    });
  });
}

describe("the running profit and loss", () => {
  it("adds realised and unrealised in exact paise", () => {
    expect(runningRows("1676.01", "1288.50", 0)).toEqual([
      ["realised today", "1676.01"],
      ["unrealised now", "1288.50"],
      ["total", "2964.51"],
    ]);
  });

  it("holds the total back rather than reporting a partial one", () => {
    expect(runningRows("1676.01", null, 1)[2]).toEqual([
      "total",
      "not priced: an open box has no live book",
    ]);
    expect(runningRows(null, "10.00", 1)[2]?.[1]).toBe(
      "not priced: an open box has no live book",
    );
  });

  it("says no pass has run rather than blaming an open box that does not exist", () => {
    expect(runningRows("0.00", null, 0)).toEqual([
      ["realised today", "0.00"],
      ["unrealised now", "no watcher pass yet"],
      ["total", "no watcher pass yet"],
    ]);
  });

  it("counts a loss down", () => {
    expect(runningRows("-450.00", "100.00", 0)[2]).toEqual(["total", "-350.00"]);
  });

  it("keeps paper and live apart in their own blocks", () => {
    published(
      marksView({ priced: 2, unrealised: { paper: "1288.50", live: "400.00" } }),
      "1676.01",
      "850.00",
    );
    render(<RunningTotals />);

    const paper = within(screen.getByLabelText("PAPER · simulated"));
    expect(paper.getByText("1676.01")).toBeInTheDocument();
    expect(paper.getByText("1288.50")).toBeInTheDocument();
    expect(paper.getByText("2964.51")).toBeInTheDocument();

    const live = within(screen.getByLabelText("LIVE · real money"));
    expect(live.getByText("850.00")).toBeInTheDocument();
    expect(live.getByText("1250.00")).toBeInTheDocument();
    expect(
      live.queryByText("2964.51"),
      "a live block must never carry a paper figure",
    ).toBeNull();
  });

  it("names the age when the feed has gone silent", () => {
    expect(staleNote(false, 120)).toBeNull();
    expect(staleNote(true, 41_000)).toBe("stale 41s");
    expect(staleNote(true, null)).toBe("stale: no frame yet");
  });
});

describe("the open trades table", () => {
  const open = tradeCycle({
    intent: "2026-09-28-000001",
    state: "open",
    realised_net: null,
    exit_reason: null,
    closed_at_ms: null,
  });

  it("joins the live mark to the open row by intent", () => {
    published(
      marksView({
        priced: 1,
        rows: [boxMark({ intent: "2026-09-28-000001", net_pnl: "612.25" })],
      }),
      "0.00",
      "0.00",
    );
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getByText("612.25")).toHaveClass("pnl-pos");
    expect(screen.getByText("realisable 1188.50")).toBeInTheDocument();
    expect(screen.getByText(/1 marked this pass/)).toBeInTheDocument();
  });

  it("greys the live cells and names the age when the feed is stale", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({
            marks: marksView({
              priced: 1,
              rows: [boxMark({ intent: "2026-09-28-000001", net_pnl: "612.25" })],
            }),
          }),
        }),
        feedAgeMs: 41_000,
        feedSilenceLimitMs: 40_000,
      });
    });
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getByText("612.25").closest("span.live-cell--stale")).not.toBeNull();
    expect(screen.getAllByText("stale 41s").length).toBeGreaterThan(0);
  });

  it("shows why a box has no mark instead of a zero", () => {
    published(
      marksView({
        unpriced: 1,
        rows: [
          boxMark({
            intent: "2026-09-28-000001",
            net_pnl: null,
            realisable_net: null,
            unpriced_reason: "a leg's book is not live on this pass",
          }),
        ],
      }),
      "0.00",
      "0.00",
    );
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getAllByText("a leg's book is not live on this pass").length).toBe(3);
    expect(screen.queryByText("0.00")).toBeNull();
  });

  it("says a legged box reports when it is flat, since it carries no mark", () => {
    published(marksView(), "0.00", "0.00");
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getAllByText("P&L when flat").length).toBe(3);
  });
});
