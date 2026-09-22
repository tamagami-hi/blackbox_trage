import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { FeedTelemetry } from "../../src/panels/FeedTelemetry";
import { formatMillis } from "../../src/components/Value";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { feed, marketData, snapshot } from "../support/factories";

function show(overrides: Parameters<typeof marketData>[0] = {}, feedOverrides = {}) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        feed: feed({ market_data: marketData(overrides), ...feedOverrides }),
      }),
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

  it("reports the instruments in the frame just applied", () => {
    show({ updates_this_tick: 7 });
    expect(screen.getByText("7")).toBeInTheDocument();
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
});

describe("millisecond formatting", () => {
  it("stays in milliseconds below a second and converts above it", () => {
    expect(formatMillis(0)).toBe("0 ms");
    expect(formatMillis(3)).toBe("3 ms");
    expect(formatMillis(999)).toBe("999 ms");
    expect(formatMillis(1_000)).toBe("1.00 s");
    expect(formatMillis(1_512)).toBe("1.51 s");
    expect(formatMillis(40_000)).toBe("40.0 s");
    expect(formatMillis(59_999)).toBe("60.0 s");
    expect(formatMillis(60_000)).toBe("1m 00s");
    expect(formatMillis(3_600_000)).toBe("60m 00s");
  });
});
