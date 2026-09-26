import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import { TradingEngine, gainVsMargin, successRate } from "../../../src/box_arbitrage/panels/TradingEngine";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { executionView, profilesView, snapshot, modeView } from "../../support/factories";
import type { SavedProfile } from "../../../src/box_arbitrage/types/profile";

const PROFILE = {
  selector: { band: "two", refresh_ms: 50, min_days_to_expiry: 1 },
  margin: {
    entered_budget_paise: 50_000_000,
    authoritative_source: "entered_budget",
    increase_with_realised_profit: false,
    decrease_with_realised_loss: false,
    refresh_seconds: 0,
    pad_percent: 120,
  },
  watcher: {
    heartbeat_ms: 50,
    entry_gate_paise: 120_000,
    safety_buffer_paise: 15_000,
    entry_slippage_paise: 25_000,
    exit_slippage_paise: 25_000,
    entry_gate_per_unit_paise: 0,
    safety_buffer_per_unit_paise: 0,
    entry_slippage_per_unit_paise: 0,
    exit_slippage_per_unit_paise: 0,
    long_boxes: true,
    short_boxes: true,
    duplication: "highest_expected_net",
    quantity_aware: true,
    depth_pad_percent: 10,
  },
  exits: {
    convergence_floor_paise: 20_000,
    convergence_percent: 20,
    profit_capture_percent: 75,
    minimum_capture_percent: 75,
    minimum_exit_net_paise: 60_000,
    minimum_exit_net_per_unit_paise: 0,
    floor: "realisable_net",
    expiry_safety_minutes: 45,
    minimum_hold_ms: 2_000,
  },
} as SavedProfile;

describe("the arbitrage engine panel", () => {
  beforeEach(() => resetEngine());

  it("reads every figure from the engine and never says not built", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({ active_name: "default", active_profile: PROFILE }),
          execution: executionView({
            live: modeView({
              sent: 4,
              established: 3,
              aborted: 1,
              open: 2,
              settled: 1,
              realised_gains: "1676.01",
              realised_losses: "120.00",
              realised_net: "1556.01",
            }),
          }),
        }),
      });
    });
    render(<TradingEngine />);

    expect(screen.queryByText(/not built/)).toBeNull();
    expect(screen.getByText("1200.00")).toBeInTheDocument();
    expect(screen.getByText("±2 strikes")).toBeInTheDocument();
    expect(screen.getByText("one per underlying, max profit")).toBeInTheDocument();
    expect(screen.getByText("75.0%")).toBeInTheDocument();
    expect(screen.getByText("1676.01")).toBeInTheDocument();
  });

  it("says no profile is applied rather than showing zeroes", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot() });
    });
    render(<TradingEngine />);
    expect(screen.getByText("none applied")).toBeInTheDocument();
  });

  it("states the realised net against the budget, and refuses a missing budget", () => {
    const tally = modeView({ realised_gains: "1500.00", realised_losses: "500.00", realised_net: "1000.00" });
    expect(gainVsMargin(tally, "500000.00")).toBe("0.20%");
    expect(gainVsMargin(tally, "0")).toBe("no budget set");
    expect(successRate(modeView({ sent: 0 }))).toBe("no entry yet");
  });

  it("keeps live and paper figures in their own marked blocks and never adds them", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({ active_name: "default", active_profile: PROFILE }),
          execution: executionView({
            live: modeView({ sent: 1, realised_gains: "0.00", realised_losses: "3024.05", realised_net: "-3024.05" }),
            paper: modeView({ sent: 40, realised_gains: "165000.00", realised_losses: "0.00", realised_net: "165000.00" }),
          }),
        }),
      });
    });
    render(<TradingEngine />);

    const liveStatement = screen.getAllByLabelText("LIVE · real money")[1] as HTMLElement;
    const paperStatement = screen.getAllByLabelText("PAPER · simulated")[1] as HTMLElement;
    expect(within(liveStatement).getByText("-3024.05")).toBeInTheDocument();
    expect(within(liveStatement).queryByText("165000.00")).toBeNull();
    expect(within(paperStatement).getAllByText("165000.00").length).toBeGreaterThan(0);
    expect(screen.queryByText("161975.95"), "paper and live are never summed").toBeNull();
  });
});
