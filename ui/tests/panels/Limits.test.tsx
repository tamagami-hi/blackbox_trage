import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { Limits, throttles, usage } from "../../src/panels/Limits";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { metrics, snapshot } from "../support/factories";
import type { LimitRow } from "../../src/types/api";

function row(overrides: Partial<LimitRow> = {}): LimitRow {
  return {
    key: "consents",
    label: "login consent generations",
    used: { value: 25, capability: "built" },
    cap: 25,
    window: "per day",
    source: "observed",
    depletes: true,
    ...overrides,
  };
}

function rowFor(label: string): HTMLTableRowElement {
  const line = screen.getByText(label).closest("tr");
  if (line === null) {
    throw new Error(`${label} is not rendered inside a table row`);
  }
  return line;
}

describe("the limits panel", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than reporting zero consumption", () => {
    render(<Limits />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("reads a spent budget as spent", () => {
    expect(usage(row())).toBe(1);
    expect(usage(row({ used: { value: 20, capability: "built" } }))).toBe(0.8);
  });

  it("never reads a full subscribe message as a spent budget", () => {
    const batch = row({
      key: "instruments_per_message",
      label: "largest subscribe message",
      used: { value: 100, capability: "built" },
      cap: 100,
      window: "per message",
      depletes: false,
    });

    expect(
      usage(batch),
      "batching to exactly the documented maximum is the design, not a fault",
    ).toBeNull();
  });

  it("shows the batch the engine built instead of NOT BUILT", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot({ metrics: metrics() }) });
    });
    render(<Limits />);

    const line = rowFor("largest subscribe message");
    const cells = Array.from(line.querySelectorAll("td"));

    expect(cells.map((cell) => cell.textContent)).toEqual([
      "largest subscribe message",
      "100",
      "100",
      "per message",
    ]);
    expect(
      line.querySelector(".bar"),
      "a shape limit draws no consumption bar, so it cannot read as spent",
    ).toBeNull();
    expect(line.getAttribute("data-full")).toBe("false");
  });
  it("says why Telegram last failed, and says nothing when it has not", () => {
    const base = metrics();
    act(() => {
      useEngine.setState({ snapshot: snapshot({ metrics: base }) });
    });
    const { unmount } = render(<Limits />);
    expect(screen.queryByText("last Telegram failure")).not.toBeInTheDocument();
    unmount();

    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          metrics: {
            ...base,
            limits: {
              ...base.limits,
              telegram_failure: "Telegram returned HTTP 429: Too Many Requests",
            },
          },
        }),
      });
    });
    render(<Limits />);
    expect(screen.getByText("last Telegram failure")).toBeInTheDocument();
    expect(
      screen.getByText("Telegram returned HTTP 429: Too Many Requests"),
    ).toBeInTheDocument();
  });
});

describe("the 429 counts", () => {
  it("says none until Dhan refuses a call", () => {
    expect(
      throttles([
        { category: "quote", today: 0, pauses: true },
        { category: "order", today: 0, pauses: false },
      ]),
    ).toBe("none");
  });

  it("names each category that was refused, and which of them is not paused", () => {
    expect(
      throttles([
        { category: "quote", today: 5, pauses: true },
        { category: "non-trading", today: 0, pauses: true },
        { category: "order", today: 2, pauses: false },
      ]),
    ).toBe("quote 5 · order 2, not paused");
  });

  it("shows the counts and the pause on the panel", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          metrics: metrics({
            limits: {
              ...metrics().limits,
              throttled: [{ category: "quote", today: 5, pauses: true }],
              throttle_pause: "5s, dhan-429-cooldown-undocumented-unverified",
            },
          }),
        }),
      });
    });
    render(<Limits />);

    expect(screen.getByText("quote 5")).toBeInTheDocument();
    expect(
      screen.getByText("5s, dhan-429-cooldown-undocumented-unverified"),
      "the cooldown is Dhan's undocumented one, so the label says so",
    ).toBeInTheDocument();
  });
});
