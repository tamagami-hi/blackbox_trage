import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { FeedTelemetry } from "../../src/panels/FeedTelemetry";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { catalog, feed, marketData, snapshot } from "../support/factories";

describe("the feed telemetry panel", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than reporting a disconnected feed it has not heard from", () => {
    render(<FeedTelemetry />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("separates what was sent from what is actually quoting", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog({ spot_instruments: 215, band_subscribed: 4730 }),
          feed: feed({
            market_data: marketData({ spots_live: 215, contracts_live: 3900, depth_live: 3880 }),
          }),
        }),
      });
    });
    render(<FeedTelemetry />);

    expect(screen.getByText("4,945 sent in 51 messages")).toBeInTheDocument();
    expect(
      screen.getByText("3,900 of 4,730"),
      "subscribing 4,730 legs is not the same as 4,730 legs quoting",
    ).toBeInTheDocument();
    expect(screen.getByText("3,880 of 4,730")).toBeInTheDocument();
    expect(screen.getByText("215 of 215")).toBeInTheDocument();
  });

  it("reads nothing as quoting before a single packet arrives", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog({ band_subscribed: 4730 }),
          feed: feed({
            frames: 0,
            market_data: marketData({
              spots_live: 0,
              contracts_live: 0,
              depth_live: 0,
              packets: 0,
            }),
          }),
        }),
      });
    });
    render(<FeedTelemetry />);

    expect(
      screen.getAllByText("0 of 4,730"),
      "a subscribed but silent universe must read as zero coverage, not as ready",
    ).toHaveLength(2);
  });

  it("marks refused packets as a fault rather than a tally", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({
            market_data: marketData({ unrouted: 4, malformed: 1, unsupported: 12 }),
          }),
        }),
      });
    });
    render(<FeedTelemetry />);

    const refused = screen.getByText("4 unrouted, 1 malformed, 12 unsupported");
    expect(refused).toBeInTheDocument();
    expect(refused.className).toBe("error");
  });

  it("shows the connection generation so a reconnect is visible", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({ connects: 3, market_data: marketData({ generation: 3 }) }),
        }),
      });
    });
    render(<FeedTelemetry />);

    expect(screen.getByText("connection generation")).toBeInTheDocument();
    expect(
      screen.getByText("connection generation").parentElement?.textContent,
      "a reconnect must be visible as a new generation",
    ).toBe("connection generation3");
  });
});
