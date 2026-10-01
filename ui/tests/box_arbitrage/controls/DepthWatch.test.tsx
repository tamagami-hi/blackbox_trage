import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DepthWatchGroup } from "../../../src/box_arbitrage/controls/DepthWatch";
import { resetEngine } from "../../../src/stores/engine";
import type { WatcherSettings } from "../../../src/types/api";

function watcher(change: Partial<WatcherSettings> = {}): WatcherSettings {
  return {
    heartbeat_ms: 50,
    entry_gate_paise: 70_000,
    safety_buffer_paise: 20_000,
    entry_slippage_paise: 10_000,
    exit_slippage_paise: 10_000,
    entry_gate_per_unit_paise: 0,
    safety_buffer_per_unit_paise: 0,
    entry_slippage_per_unit_paise: 0,
    exit_slippage_per_unit_paise: 0,
    long_boxes: true,
    short_boxes: true,
    duplication: "highest_expected_net",
    quantity_aware: true,
    depth_pad_percent: 20,
    near_percent: 80,
    near_linger_ms: 5_000,
    twenty_level_feed: true,
    twenty_level_confirmation: false,
    twenty_level_decides: false,
    twenty_level_exits: false,
    quote_before_depth: true,
    ...change,
  };
}

describe("the 20-level depth controls", () => {
  it("turns the websocket off together with its dependent gates", async () => {
    const setWatcher = vi.fn();
    const requireQuote = vi.fn();
    render(<DepthWatchGroup watcher={watcher({ twenty_level_confirmation: true, twenty_level_decides: true, twenty_level_exits: true })} setWatcher={setWatcher} requireQuote={requireQuote} />);

    await userEvent.click(screen.getByLabelText("20-level websocket on"));

    expect(setWatcher).toHaveBeenLastCalledWith({
      twenty_level_feed: false,
      twenty_level_confirmation: false,
      twenty_level_decides: false,
      twenty_level_exits: false,
    });
    expect(requireQuote).toHaveBeenCalledOnce();
  });

  it("locks depth gates while the websocket is off but leaves the near-table rule editable", () => {
    render(<DepthWatchGroup watcher={watcher({ twenty_level_feed: false })} setWatcher={vi.fn()} />);
    expect(screen.getByLabelText("20-level confirmation off")).toBeDisabled();
    expect(screen.getByLabelText("20-level decides off")).toBeDisabled();
    expect(screen.getByLabelText("quote before 20-level on")).toBeDisabled();
    expect(screen.getByLabelText("near share")).toBeEnabled();
  });

  it("turns the confirmation on from off", async () => {
    const setWatcher = vi.fn();
    render(<DepthWatchGroup watcher={watcher()} setWatcher={setWatcher} />);

    await userEvent.click(screen.getByLabelText("20-level confirmation off"));

    expect(setWatcher).toHaveBeenCalledWith({ twenty_level_confirmation: true });
  });

  it("clears the linger with the share, so the pair is never half set", async () => {
    const setWatcher = vi.fn();
    render(<DepthWatchGroup watcher={watcher()} setWatcher={setWatcher} />);

    const share = screen.getByLabelText("near share");
    await userEvent.clear(share);
    await userEvent.type(share, "0");

    expect(setWatcher).toHaveBeenLastCalledWith({ near_percent: null, near_linger_ms: null });
  });

  it("writes a share typed in", async () => {
    const setWatcher = vi.fn();
    render(<DepthWatchGroup watcher={watcher({ near_percent: null, near_linger_ms: null })} setWatcher={setWatcher} />);

    const share = screen.getByLabelText("near share");
    await userEvent.clear(share);
    await userEvent.type(share, "85");

    expect(setWatcher).toHaveBeenLastCalledWith({ near_percent: 85 });
  });
});

describe("the 20-level book decides (EVAL-9 step 2)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("is locked while confirmation is off, since the engine refuses it alone", () => {
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    const toggle = screen.getByLabelText("20-level decides off") as HTMLButtonElement;
    expect(toggle.disabled).toBe(true);
  });

  it("turns on once confirmation is on, and turning confirmation off turns it off too", async () => {
    const setWatcher = vi.fn();
    render(
      <DepthWatchGroup
        watcher={watcher({ twenty_level_confirmation: true })}
        setWatcher={setWatcher}
      />,
    );
    await userEvent.click(screen.getByLabelText("20-level decides off"));
    expect(setWatcher).toHaveBeenLastCalledWith({ twenty_level_decides: true });

    await userEvent.click(screen.getByLabelText("20-level confirmation on"));
    expect(setWatcher).toHaveBeenLastCalledWith({
      twenty_level_confirmation: false,
      twenty_level_decides: false,
    });
  });
});

describe("the quote at promotion (PRE-7)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("loads on and turns off; what it filtered is on the live evaluation's stage 2 card", async () => {
    const setWatcher = vi.fn();
    render(<DepthWatchGroup watcher={watcher()} setWatcher={setWatcher} />);

    expect(screen.queryByText(/promoted/)).toBeNull();
    await userEvent.click(screen.getByLabelText("quote before 20-level on"));
    expect(setWatcher).toHaveBeenLastCalledWith({ quote_before_depth: false });
  });
});
