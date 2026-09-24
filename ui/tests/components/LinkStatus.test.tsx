import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { LinkStatus } from "../../src/components/LinkStatus";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { frame } from "../support/factories";

describe("the link indicator", () => {
  beforeEach(resetEngine);
  afterEach(() => {
    vi.useRealTimers();
  });

  it("says connecting before the first frame arrives", () => {
    render(<LinkStatus />);
    expect(screen.getByRole("status")).toHaveTextContent("connecting");
  });

  it("reports live only once a frame has arrived on a synchronised stream", () => {
    useEngine.getState().applyFrame(frame({ published_at_ms: Date.now() }));
    useEngine.setState({ synchronised: true, receivedAt: Date.now() });

    render(<LinkStatus />);

    expect(screen.getByRole("status")).toHaveTextContent("live");
    expect(screen.getByText("250 ms")).toBeInTheDocument();
  });

  it("shows a stale reading rather than a live one when the feed has gone quiet", () => {
    useEngine.getState().applyFrame(frame({ feed_age_ms: 41_000 }));
    useEngine.setState({ synchronised: true, receivedAt: Date.now() });

    render(<LinkStatus />);

    expect(screen.getByRole("status")).toHaveTextContent("data stale");
  });

  it("surfaces a sequence gap count and an error string", () => {
    useEngine.setState({
      link: "open",
      synchronised: true,
      receivedAt: Date.now(),
      publishIntervalMs: 250,
      gaps: 3,
      error: "unreadable frame",
    });

    render(<LinkStatus />);

    expect(screen.getByText("3 gap(s)")).toBeInTheDocument();
    expect(screen.getByText("unreadable frame")).toBeInTheDocument();
  });

  it("turns stale when frames stop arriving, without waiting for another frame", () => {
    vi.useFakeTimers();
    useEngine.getState().applyFrame(frame({ published_at_ms: Date.now() }));
    useEngine.setState({ synchronised: true });
    render(<LinkStatus />);
    expect(screen.getByRole("status")).toHaveTextContent("live");

    act(() => {
      vi.advanceTimersByTime(5_000);
    });

    expect(
      screen.getByRole("status"),
      "a stream that stops without an error event must not keep saying live",
    ).toHaveTextContent("data stale");
  });

  it("does not call a stream silent between the heartbeats the engine sends when idle", () => {
    vi.useFakeTimers();
    useEngine
      .getState()
      .applyFrame(frame({ published_at_ms: Date.now(), publish_interval_ms: 250, heartbeat_ms: 1_000 }));
    useEngine.setState({ synchronised: true });
    render(<LinkStatus />);

    act(() => {
      vi.advanceTimersByTime(1_400);
    });
    expect(
      screen.getByRole("status"),
      "an idle engine publishes once a second, so a gap under that grace is not silence",
    ).toHaveTextContent("live");

    act(() => {
      vi.advanceTimersByTime(2_200);
    });
    expect(screen.getByRole("status")).toHaveTextContent("data stale");
  });
});
