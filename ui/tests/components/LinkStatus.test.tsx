import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { LinkStatus } from "../../src/components/LinkStatus";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { frame } from "../support/factories";

describe("the link indicator", () => {
  beforeEach(resetEngine);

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
});
