import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DepthWatchGroup } from "../../../src/box_arbitrage/controls/DepthWatch";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import type { AtQuoteView, RealTimeView, WatcherSettings } from "../../../src/types/api";
import {
  atQuote,
  depthFeed,
  feed,
  marketData,
  realTime,
  snapshot,
  watcherView,
} from "../../support/factories";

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
    twenty_level_confirmation: false,
    twenty_level_decides: false,
    twenty_level_exits: false,
    quote_before_depth: true,
    ...change,
  };
}

describe("the 20-level depth controls", () => {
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

function engineWith(real: Partial<RealTimeView>, watched: number) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        feed: feed({
          depth: depthFeed({ real_time: realTime(real) }),
          market_data: marketData({ deep_books: watched }),
        }),
      }),
    });
  });
}

function lineIn(label: string): string {
  const line = screen.getByLabelText(label);
  const group = line.closest(".group");
  expect(group?.querySelector(".group-label")?.textContent).toBe("20-level depth");
  return line.textContent ?? "";
}

describe("is the 20-level feed real time (FEED-12, metric 1)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("says it waits for the engine before any snapshot", () => {
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth real time metric")).toBe("real time: waiting for the engine");
  });

  it("says why before any figure exists", () => {
    engineWith({}, 0);
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth real time metric")).toBe("real time: no contract on the depth feed yet");
  });

  it("says the feeds are not compared while no contract has both books live", () => {
    engineWith({}, 12);
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth real time metric")).toBe(
      "real time: no contract has both its books live yet, so the feeds are not compared",
    );
  });

  it("sits in the 20-level depth group with the rates, the misses each way and the median lead", () => {
    engineWith(
      {
        compared: 12,
        depth_updates_last_second: 418,
        main_updates_last_second: 390,
        depth_touches: 1_204,
        main_touches: 1_190,
        missed_by_depth: 3,
        missed_by_main: 12,
        lead_us: { p50: -1_500, p90: 4_200, samples: 256 },
      },
      12,
    );
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth real time metric")).toBe(
      "real time: 418 updates a second on 20 levels against the main feed's 390; touches missed 3 by 20 levels, 12 by the main feed; median lead -1.5 ms",
    );
  });
});

function engineQuoted(quote: Partial<AtQuoteView>) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ feed: feed({ depth: depthFeed({ at_quote: atQuote(quote) }) }) }),
    });
  });
}

describe("does the 20-level book agree with Dhan's quote (FEED-12, metric 2)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("says why before any quote call has covered a 20-level book", () => {
    engineQuoted({});
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth quote agreement metric")).toBe(
      "at Dhan's quote: no quote call has covered a 20-level book yet",
    );
  });

  it("sits in the 20-level depth group with the touch gap and the count that matters", () => {
    engineQuoted({
      compared: 1_240,
      touch_gap: { p50: "₹0.05", p90: "₹0.40", samples: 2_480 },
      deep_passed_quote_refused: 3,
    });
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    expect(lineIn("depth quote agreement metric")).toBe(
      "at Dhan's quote: the 20-level touch sits ₹0.05 from the quote at the median, ₹0.40 at the 90th, over 1,240 contracts; 20-level passed, quote refused: 3",
    );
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

  it("carries the quote agreement line that justifies it, in the same group", () => {
    engineQuoted({});
    render(<DepthWatchGroup watcher={watcher()} setWatcher={vi.fn()} />);
    const decides = screen.getByLabelText("20-level decides off");
    const line = screen.getByLabelText("depth quote agreement metric");
    const near = screen.getByText("near share");
    const follows = Node.DOCUMENT_POSITION_FOLLOWING;
    expect(decides.compareDocumentPosition(line) & follows).toBe(follows);
    expect(line.compareDocumentPosition(near) & follows).toBe(follows);
    expect(lineIn("depth quote agreement metric")).toContain("no quote call");
  });
});

describe("the 20-level exit walk", () => {
  it("loads off and turns on without 20-level confirmation, which gates entries only", async () => {
    const setWatcher = vi.fn();
    render(<DepthWatchGroup watcher={watcher()} setWatcher={setWatcher} />);
    const toggle = screen.getByLabelText("20-level exit walk off") as HTMLButtonElement;
    expect(toggle.disabled).toBe(false);

    await userEvent.click(toggle);

    expect(setWatcher).toHaveBeenLastCalledWith({ twenty_level_exits: true });
  });
});

describe("the quote at promotion (PRE-7)", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("loads on, turns off, and shows what it filtered", async () => {
    const setWatcher = vi.fn();
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({
            promotions_waiting: 2,
            promotions_promoted: 5,
            promotions_refused: 7,
          }),
        }),
      });
    });
    render(<DepthWatchGroup watcher={watcher()} setWatcher={setWatcher} />);

    expect(lineIn("promotion quote metric")).toBe(
      "waiting for Dhan's quote: 2 · promoted to the 20-level socket: 5 · refused at the quote this run: 7",
    );
    await userEvent.click(screen.getByLabelText("quote before 20-level on"));
    expect(setWatcher).toHaveBeenLastCalledWith({ quote_before_depth: false });
  });
});
