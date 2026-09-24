import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { LiveEvaluation } from "../../src/panels/controls/LiveEvaluation";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { profilesView, snapshot, watcherView } from "../support/factories";
import type { WatcherView } from "../../src/types/api";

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

    expect(
      screen.getByText(
        "An unknown margin blocks admission rather than being treated as zero.",
      ),
    ).toBeInTheDocument();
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
          exit_charge_estimate: "400.00",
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
