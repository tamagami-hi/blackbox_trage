import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { App } from "../src/App";
import { api } from "../src/api/client";
import { resetEngine, useEngine } from "../src/stores/engine";
import { StubEventSource } from "./support/setup";
import { frame, readiness, snapshot } from "./support/factories";

describe("the console shell", () => {
  beforeEach(() => {
    resetEngine();
    vi.spyOn(api, "ready").mockResolvedValue(readiness());
  });

  it("opens exactly one stream on mount and closes it on unmount", () => {
    const view = render(<App />);
    expect(StubEventSource.instances).toHaveLength(1);

    view.unmount();
    expect(StubEventSource.latest().closed).toBe(true);
  });

  it("renders placeholders instead of numbers before any state arrives", () => {
    render(<App />);
    expect(
      screen.getByText("no instrument universe loaded yet"),
      "an empty universe must be stated, not shown as zero instruments",
    ).toBeInTheDocument();
  });

  it("shows the universe the engine published", () => {
    render(<App />);
    act(() => {
      StubEventSource.latest().emitMessage(frame());
    });

    expect(screen.getByText("4,945 in 51 messages")).toBeInTheDocument();
    expect(screen.getByText("4,730 legs · 215 ladders")).toBeInTheDocument();
    expect(screen.getByText("55 of 5,000 spare")).toBeInTheDocument();
    expect(screen.getByText("NIFTY")).toBeInTheDocument();
    expect(screen.getByText("BANKNIFTY")).toBeInTheDocument();
    expect(
      screen.getByText(/dropped for having no spot instrument: NSE_FNO ORPHANIDX/),
      "a dropped underlying must stay visible in the interface too",
    ).toBeInTheDocument();
  });

  it("lists the engine's readiness reasons verbatim", async () => {
    render(<App />);
    act(() => {
      useEngine.setState({
        readyReasons: ["the market feed is not connected"],
        snapshot: snapshot({
          phase: "feed_disconnected",
          phase_label: "feed disconnected",
        }),
      });
    });

    expect(
      await screen.findByText("the market feed is not connected"),
    ).toBeInTheDocument();
  });
});
