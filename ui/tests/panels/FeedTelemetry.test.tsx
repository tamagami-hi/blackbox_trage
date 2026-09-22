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

function show(overrides: Parameters<typeof marketData>[0] = {}, feedOverrides = {}) {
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

  it("reports the updates and the instruments that sent them apart", () => {
    show({ updated_last_second: 900, updates_last_second: 6_200, updates_this_tick: 7 });

    expect(valueOf("instruments a second")).toBe("900 of 4,945");
    expect(
      valueOf("updates a second"),
      "900 instruments sending 6,200 updates is the pair that says whether the feed is slow \
       or the instruments are quiet",
    ).toBe("6,200 (7 this tick)");
  });

  it("reads zero when a second passed with no updates", () => {
    show({ updated_last_second: 0, updates_this_tick: 0 });

    expect(
      screen.getByText("0 of 4,945"),
      "a silent second must read as silent rather than as the last busy one",
    ).toBeInTheDocument();
  });

  it("shows the connection generation so a reconnect is visible", () => {
    show({ generation: 3 }, { connects: 3, disconnects: 2 });

    expect(
      screen.getByText("connection generation").parentElement?.textContent,
    ).toBe("connection generation3");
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
