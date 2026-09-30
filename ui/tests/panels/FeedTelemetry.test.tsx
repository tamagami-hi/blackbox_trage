import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { FeedTelemetry } from "../../src/panels/FeedTelemetry";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { feed, frame, market, marketData, snapshot } from "../support/factories";

function valueOf(label: string): string {
  const row = screen.getByText(label).parentElement;
  if (row === null) {
    throw new Error(`${label} is not rendered inside a row`);
  }
  return row.textContent?.slice(label.length) ?? "";
}

function show(
  overrides: Parameters<typeof marketData>[0] = {},
  feedOverrides = {},
  scheduleOverrides: Parameters<typeof market>[0] = {},
) {
  const published = frame();
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        feed: feed({ market_data: marketData(overrides), ...feedOverrides }),
        market: market(scheduleOverrides),
      }),
      feedSilenceLimitMs: published.feed_silence_limit_ms,
    });
  });
  render(<FeedTelemetry />);
}

describe("the feed telemetry panel", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than reporting a feed it has not heard from", () => {
    render(<FeedTelemetry />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("reports how much of the universe updated in the last second", () => {
    show({ updated_last_second: 4_901 });

    expect(
      screen.getByText("4,901 of 4,945"),
      "a rate against the whole universe is what says the feed is covering it",
    ).toBeInTheDocument();
  });

  it("names what each count actually counts", () => {
    show({
      updated_last_second: 867,
      updates_last_second: 1_451,
      updates_this_tick: 1,
      sweep_seen: 4_100,
      sweeps_completed: 12,
    });

    expect(valueOf("instruments")).toBe("867 of 4,945");
    expect(
      valueOf("updates"),
      "867 instruments sending 1,451 updates is the pair that says whether the feed is slow \
       or the instruments are quiet",
    ).toBe("1,451");
    expect(valueOf("last frame")).toBe("1");
  });

  it("shows how far the current sweep of the universe has got", () => {
    show({ sweep_seen: 4_100, sweeps_completed: 12 });

    expect(valueOf("seen this sweep")).toBe("4,100 of 4,945");
    expect(valueOf("sweeps completed")).toBe("12");
  });

  it("separates activity from the book a box would actually trade on", () => {
    show({
      activity: { age_ms: 2_400, missing: 0, tracked: 4_945 },
      books: { age_ms: 41_000, missing: 0, tracked: 4_730 },
      spot_quotes: { age_ms: 900, missing: 0, tracked: 215 },
    });

    expect(
      valueOf("oldest activity"),
      "an open interest packet counts as activity, so this bound is looser than the book",
    ).toBe("2.40 s");
    expect(
      valueOf("oldest book"),
      "the depth a four-leg box is priced against can be far older than the last packet",
    ).toBe("41.0 s");
    expect(
      valueOf("oldest spot (REST)"),
      "spots come by REST, so their age is the REST store's, not a feed tick's",
    ).toBe("900 ms");
  });

  it("names the instruments it has not heard from rather than hiding them behind an age", () => {
    show({ activity: { age_ms: 2_400, missing: 3, tracked: 4_945 } });

    expect(valueOf("oldest activity")).toBe("2.40 s (3 unheard)");
  });

  it("says how many it is waiting on before any instrument has reported", () => {
    show({ activity: { age_ms: null, missing: 4_945, tracked: 4_945 } });

    expect(
      valueOf("oldest activity"),
      "a bare dash cannot tell a fresh connection apart from an empty universe",
    ).toBe("waiting on 4,945");
  });

  it("reads as nothing to report when the universe is empty", () => {
    show({ books: { age_ms: null, missing: 0, tracked: 0 } });

    expect(valueOf("oldest book")).toBe("—");
  });

  it("reads zero when a second passed with no updates", () => {
    show({
      updated_last_second: 0,
      updates_last_second: 0,
      updates_this_tick: 0,
    });

    expect(
      valueOf("instruments"),
      "a silent second must read as silent rather than as the last busy one",
    ).toBe("0 of 4,945");
  });

  it("shows the connection generation so a reconnect is visible", () => {
    show({ generation: 3 }, { connects: 3, disconnects: 2 });

    expect(valueOf("generation")).toBe("3");
    expect(screen.getByText("3 (2 dropped)")).toBeInTheDocument();
  });

  it("says nothing has been lost before the first recovery", () => {
    show();

    expect(valueOf("recovery")).toBe("none: the feed has not been lost");
  });

  it("times each recovery from the loss to the first frame, and names the worst", () => {
    show({}, { recoveries: 3, last_recovery_ms: 2_480, slowest_recovery_ms: 9_100 });

    expect(valueOf("recovery")).toBe("3 in 2.48 s, worst 9.10 s");
  });

  it("says the feed is coming back at once rather than showing a stale figure", () => {
    show({}, { retrying: true, lost_at_ms: 1_790_000_000_000, last_recovery_ms: 2_480 });

    expect(valueOf("recovery")).toBe("reconnecting now, with no wait");
  });

  it("says it is waiting for the first frame while a recovery is in flight", () => {
    show({}, { lost_at_ms: 1_790_000_000_000 });

    expect(valueOf("recovery")).toBe("lost, waiting for the first frame");
  });

  it("leaves the broker session and the universe to their own panels", () => {
    show();

    expect(screen.queryByText("dhan login")).toBeNull();
    expect(screen.queryByText("spots priced by REST")).toBeNull();
    expect(screen.queryByText("packets refused")).toBeNull();
  });

  it("shows the silence limit it judges staleness against", () => {
    show();

    expect(
      valueOf("silence limit"),
      "the console must print the threshold it uses, not hold a number it never shows",
    ).toBe("40.0 s");
  });

  it("counts down to the scheduled close while the window is open", () => {
    show({}, {}, { feed_window_open: true, until_feed_close: "2h 14m" });

    expect(valueOf("closes in")).toBe("2h 14m");
  });

  it("calls a scheduled close a close rather than a fault", () => {
    show(
      {},
      { connected: false },
      { feed_window_open: false, until_feed_close: "23h 43m" },
    );

    expect(
      screen.getByText("closed for the day"),
      "after 15:43 a disconnected feed is the schedule working, and reading it as a fault \
       would send someone looking for a broken socket",
    ).toBeInTheDocument();
    expect(screen.queryByText("disconnected")).toBeNull();
    expect(
      valueOf("closes in"),
      "counting down to tomorrow's close from an evening with no socket says nothing",
    ).toBe("—");
  });

  it("still reports a fault when the feed drops inside the window", () => {
    show(
      {},
      { connected: false },
      { feed_window_open: true, until_feed_close: "2h 14m" },
    );

    expect(screen.getByText("disconnected")).toBeInTheDocument();
    expect(screen.queryByText("closed for the day")).toBeNull();
  });
});
