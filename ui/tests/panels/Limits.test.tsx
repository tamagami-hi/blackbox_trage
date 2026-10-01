import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { Limits, throttleCell, usage } from "../../src/panels/Limits";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { metrics, snapshot } from "../support/factories";
import type { CategoryRow, LimitRow } from "../../src/types/api";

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

describe("Dhan's REST, category by category", () => {
  const nonTrading: CategoryRow = {
    category: "non-trading",
    per_second: 20,
    granted_today: 9_000,
    busiest_second: 16,
    throttled_today: 21,
    last_throttled_at_ms: 1_790_830_000_000,
    pauses: true,
  };

  it("says none until Dhan refuses a call, and which refusals are not paused", () => {
    expect(throttleCell({ ...nonTrading, throttled_today: 0 })).toBe("none");
    expect(throttleCell(nonTrading)).toBe("21");
    expect(throttleCell({ ...nonTrading, category: "order", pauses: false })).toBe(
      "21, not paused",
    );
  });

  it("shows each category's calls, busiest second against its cap, 429s and the last one", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          metrics: metrics({
            limits: { ...metrics().limits, categories: [nonTrading] },
          }),
        }),
      });
    });
    render(<Limits />);

    const row = screen.getByText("non-trading").closest("tr");
    expect(row?.getAttribute("data-full")).toBe("true");
    expect(row?.textContent).toContain("9,000");
    expect(row?.textContent).toContain("16 of 20");
    expect(row?.textContent).toContain("21");
    expect(
      screen.getByText("5s, dhan-429-cooldown-undocumented-unverified"),
      "the cooldown is Dhan's undocumented one, so the label says so",
    ).toBeInTheDocument();
  });
});
