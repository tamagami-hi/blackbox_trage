import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { FeedTelemetry } from "../../src/panels/FeedTelemetry";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { feed, frame, marketData, snapshot } from "../support/factories";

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
) {
  const published = frame();
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        feed: feed({ market_data: marketData(overrides), ...feedOverrides }),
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

  it("reports the worst staleness in the universe", () => {
    show({ oldest_update_age_us: 2_400_000, never_updated: 0 });

    expect(
      valueOf("oldest update"),
      "every instrument has updated within this long, which is the bound a four-leg box cares about",
    ).toBe("2.40 s");
  });

  it("will not let the oldest reading speak for instruments that never reported", () => {
    show({ oldest_update_age_us: 2_400_000, never_updated: 3 });

    expect(valueOf("oldest update")).toBe("2.40 s (3 never)");
  });

  it("waits rather than claiming freshness before anything has arrived", () => {
    show({ oldest_update_age_us: null, never_updated: 4_945 });

    expect(valueOf("oldest update")).toBe("—");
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

  it("leaves the broker session and the universe to their own panels", () => {
    show();

    expect(screen.queryByText("dhan login")).toBeNull();
    expect(screen.queryByText("spots quoting")).toBeNull();
    expect(screen.queryByText("packets refused")).toBeNull();
  });

  it("shows the silence limit it judges staleness against", () => {
    show();

    expect(
      valueOf("silence limit"),
      "the console must print the threshold it uses, not hold a number it never shows",
    ).toBe("40.0 s");
  });
});
