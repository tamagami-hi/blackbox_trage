import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App, tabsOf } from "../src/App";
import { api } from "../src/api/client";
import { resetEngine, useEngine } from "../src/stores/engine";
import { StubEventSource } from "./support/setup";
import { algorithmView, frame, readiness, snapshot } from "./support/factories";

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

describe("the page navigation", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("opens on the master control page", () => {
    render(<App />);
    expect(
      screen.getByRole("button", { name: "Engine master control" }),
    ).toHaveAttribute("aria-current", "page");
  });

  it("opens an algorithm on its trade controls and moves between its pages", async () => {
    render(<App />);

    await userEvent.click(screen.getByRole("button", { name: "box arbitrage" }));
    expect(screen.getByRole("button", { name: "Trade controls" })).toHaveAttribute(
      "aria-current",
      "page",
    );

    await userEvent.click(screen.getByRole("button", { name: "Trade telemetry" }));
    expect(screen.getByRole("button", { name: "Trade telemetry" })).toHaveAttribute(
      "aria-current",
      "page",
    );

    await userEvent.click(
      screen.getByRole("button", { name: "Engine master control" }),
    );
    expect(
      screen.getByRole("button", { name: "Engine master control" }),
    ).toHaveAttribute("aria-current", "page");
    expect(
      screen.queryByRole("button", { name: "Trade controls" }),
      "an algorithm's pages are offered only inside its tab",
    ).toBeNull();
  });

  it("gives an algorithm that is off no tab, and returns to master when it goes off", async () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot() });
    });
    render(<App />);
    await userEvent.click(screen.getByRole("button", { name: "box arbitrage" }));
    expect(screen.getByRole("button", { name: "Trade controls" })).toBeInTheDocument();

    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          algorithms: [algorithmView({ on: false, effective: "off", pages: [] })],
        }),
      });
    });

    expect(screen.queryByRole("button", { name: "box arbitrage" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Engine master control" }),
    ).toHaveAttribute("aria-current", "page");
  });

  it("shows each algorithm's effective mode in the header from the engine's field", async () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          algorithms: [algorithmView({ mode: "live", effective: "live" })],
        }),
      });
    });
    const { container } = render(<App />);
    await userEvent.click(screen.getByRole("button", { name: "box arbitrage" }));
    expect(screen.getByText("box arbitrage · controls")).toBeInTheDocument();
    const effective = container.querySelector(".mode-effective");
    expect(effective).toHaveAttribute("data-effective", "live");
    expect(effective?.textContent).toBe(" · live");
  });

  it("keeps today's pages for an engine that sends no algorithms", () => {
    expect(tabsOf(undefined).map((tab) => tab.key)).toEqual(["box_arbitrage"]);
    expect(tabsOf(undefined)[0]?.pages).toEqual(["controls", "telemetry"]);
    expect(tabsOf([])).toEqual([]);
  });
});
