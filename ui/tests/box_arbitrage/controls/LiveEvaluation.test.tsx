import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { LiveEvaluation } from "../../../src/box_arbitrage/controls/LiveEvaluation";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { profilesView, snapshot, watcherView } from "../../support/factories";
import type { WatcherView } from "../../../src/types/api";

function withWatcher(overrides: Partial<WatcherView>) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ watcher: watcherView({ configured: true, ...overrides }) }),
    });
  });
}

describe("live evaluation beside the controls", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("waits rather than showing zeroes before the engine speaks", () => {
    render(<LiveEvaluation />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("gives the engine's own reason when nothing is configured", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({
            configured: false,
            unconfigured_reason: "no profile revision is active",
          }),
        }),
      });
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("no profile revision is active")).toBeInTheDocument();
  });

  it("does not claim nothing is active when the watcher simply has not started", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({ configured: false, unconfigured_reason: null }),
          profiles_view: profilesView({ active_name: "e2e", active_revision: 2 }),
        }),
      });
    });
    render(<LiveEvaluation />);

    expect(screen.getByText(/r2 is active, and the watcher has not reported a pass yet/)).toBeInTheDocument();
    expect(screen.queryByText(/no profile revision is active/)).not.toBeInTheDocument();
  });

  it("shows what is in flight between the watcher and the executioner", () => {
    withWatcher({
      in_flight_entries: 2,
      in_flight_margin: "90000.00",
      in_flight_exits: 1,
      exits_held: 1,
      commands_dropped: 3,
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("entries").nextSibling).toHaveTextContent("2");
    expect(screen.getByText("margin they hold").nextSibling).toHaveTextContent("90000.00");
    expect(screen.getByText("exits held: already sent").nextSibling).toHaveTextContent("1");
    expect(screen.getByText("dropped: queue full").nextSibling).toHaveTextContent("3");
  });

  it("shows a hold-back counter only once it is not zero", () => {
    withWatcher({ duplicate_in_flight: 0, duplicate_refuted: 2, commands_dropped: 0 });
    render(<LiveEvaluation />);

    expect(screen.queryByText("held: already sent")).toBeNull();
    expect(screen.queryByText("dropped: queue full")).toBeNull();
    expect(screen.getByText("held: quote refuted").nextSibling).toHaveTextContent("2");
  });

  it("refuses to read an unreadable in-flight margin as zero", () => {
    withWatcher({ in_flight_margin: null });
    render(<LiveEvaluation />);

    expect(screen.getByText("unreadable, so none admitted")).toBeInTheDocument();
  });

  it("says the entry stop has closed entries while exits carry on until the close-by", () => {
    withWatcher({ past_entries_stop: true, entries_after_entry_stop: 12 });
    const { unmount } = render(<LiveEvaluation />);
    expect(screen.getByText(/the profile's entry stop has passed/)).toBeInTheDocument();
    unmount();

    withWatcher({ past_entries_stop: true, past_close_by: true });
    render(<LiveEvaluation />);
    expect(screen.getByText(/the profile's close-by has passed/)).toBeInTheDocument();
  });

  it("says what realised profit and loss the budget counts, or that it cannot know", () => {
    withWatcher({ budget_realised_gains: "1676.01", budget_realised_losses: "450.00" });
    const { unmount } = render(<LiveEvaluation />);
    expect(screen.getByText("realised counted").nextSibling).toHaveTextContent("+1676.01 / -450.00");
    unmount();

    withWatcher({ budget_realised_gains: null, budget_realised_losses: null });
    render(<LiveEvaluation />);
    expect(screen.getByText("unknown: today's ledger overflowed")).toBeInTheDocument();
  });

  it("marks which arm is authorising without hiding the other", () => {
    withWatcher({
      authorising_arm: "depth_aware",
      touch_evaluated: 90,
      touch_qualified: 4,
      depth_evaluated: 90,
      depth_qualified: 1,
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("depth · authorising")).toBeInTheDocument();
    expect(screen.getByText("touch")).toBeInTheDocument();
  });

  it("says an unknown margin blocks rather than counting as zero", () => {
    withWatcher({ margin_unknown: 3 });
    render(<LiveEvaluation />);

    expect(screen.getByText("margin unknown, blocks").nextSibling).toHaveTextContent("3");
  });

  it("says nothing qualified rather than rendering an empty table", () => {
    withWatcher({ proposals_detail: [] });
    render(<LiveEvaluation />);

    expect(screen.getByText("nothing qualified on the last pass")).toBeInTheDocument();
  });

  it("shows a proposal with the rate card it was priced against", () => {
    withWatcher({
      proposals_detail: [
        {
          box_id: "RELIANCE|2026-10-29|long",
          direction: "long",
          quantity: 500,
          gross_edge: "2500.00",
          expected_net: "1676.01",
          entry_charges: "403.99",
          levels_used: [1, 2],
          contract_ids: [1, 2, 3, 4],
          margin_required: "45000.00",
          rate_card_version: "tariff-abc0000000000000",
        },
      ],
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("1676.01")).toBeInTheDocument();
    expect(screen.getByText(/tariff-abc0000000000000/)).toBeInTheDocument();
  });

  it("reports a drain as its own run state rather than as stopped", () => {
    withWatcher({
      run_state: "draining",
      run_state_detail: "working open boxes until flat",
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("draining")).toBeInTheDocument();
    expect(screen.getByText("working open boxes until flat")).toBeInTheDocument();
  });

  it("says why entries are stopped rather than only that they are", () => {
    withWatcher({
      entries_stopped: true,
      entries_stopped_reason: "the close-by time has passed",
    });
    render(<LiveEvaluation />);

    expect(
      screen.getByText("entries stopped: the close-by time has passed"),
    ).toBeInTheDocument();
  });

  it("lists an exit signal with the reason the engine gave", () => {
    withWatcher({
      exits_detail: [
        {
          intent: "2026-09-23-000001",
          reason: "EDGE_CONVERGED",
          net_pnl: "1200.00",
          realisable_net: "1150.00",
          remaining_edge: "40.00",
        },
      ],
    });
    render(<LiveEvaluation />);

    expect(screen.getByText("EDGE_CONVERGED")).toBeInTheDocument();
    expect(screen.getByText("2026-09-23-000001")).toBeInTheDocument();
  });
});

describe("the figures surfaced from the engine (CON-7)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("shows how much of Margin Sense's table is unmeasured and how old its oldest figure is", () => {
    withWatcher({ margin_unmeasured: 4, margin_keys: 18, margin_oldest_ms: null });
    const { unmount } = render(<LiveEvaluation />);
    expect(screen.getByText("margins unmeasured").nextSibling).toHaveTextContent("4 of 18");
    expect(screen.getByText("oldest margin").nextSibling).toHaveTextContent("—");
    unmount();

    withWatcher({ margin_unmeasured: 0, margin_keys: 18, margin_oldest_ms: 1_790_000_000_000 });
    render(<LiveEvaluation />);
    expect(screen.getByText("oldest margin").nextSibling?.textContent).not.toBe("—");
  });

  it("counts what the day's close is doing", () => {
    withWatcher({ expiring_open: 2, held_overnight: 3, entries_after_entry_stop: 12 });
    render(<LiveEvaluation />);
    expect(screen.getByText("expiring today").nextSibling).toHaveTextContent("2");
    expect(screen.getByText("held overnight").nextSibling).toHaveTextContent("3");
    expect(screen.getByText("passes after entry stop").nextSibling).toHaveTextContent("12");
  });
});
