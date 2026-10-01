import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  OrderControls,
  TradingDayControls,
} from "../../../src/box_arbitrage/controls/ExecutionControls";
import { resetProfileStore, useProfile } from "../../../src/box_arbitrage/stores/profile";
import { starterProfile } from "../../../src/box_arbitrage/stores/starter";
import type { ExecutionSettings, WatcherSettings } from "../../../src/types/api";

type Tariffs = Parameters<typeof starterProfile>[0];

function withExecution(change: Partial<ExecutionSettings>) {
  const draft = starterProfile({ brokerage_per_order_paise: 2_000 } as Tariffs);
  useProfile.setState({
    draft: { ...draft, execution: { ...draft.execution, ...change } as ExecutionSettings },
  });
}

describe("the day's close in the trading day group", () => {
  beforeEach(() => resetProfileStore());

  it("shows a profile saved without an entry stop stopping entries at its close-by", () => {
    withExecution({ close_by_ist_minute: 15 * 60 + 20, entries_stop_ist_minute: null });
    render(<TradingDayControls />);

    expect(screen.getByLabelText("entries stop")).toHaveValue("15:20");
    expect(screen.getByLabelText("close by")).toHaveValue("15:20");
  });

  it("shows the entry stop beside the close-by, and refuses one after it", () => {
    withExecution({ close_by_ist_minute: 15 * 60 + 20, entries_stop_ist_minute: 15 * 60 + 10 });
    const { unmount } = render(<TradingDayControls />);
    expect(screen.getByLabelText("entries stop")).toHaveValue("15:10");
    expect(screen.queryByText(/after the close-by/)).toBeNull();
    unmount();

    withExecution({ close_by_ist_minute: 15 * 60 + 20, entries_stop_ist_minute: 15 * 60 + 25 });
    render(<TradingDayControls />);
    expect(screen.getByText("after the close-by, which the engine will refuse")).toBeInTheDocument();
  });
});

describe("the quote before orders (PRE-6)", () => {
  beforeEach(() => resetProfileStore());

  function withDecides(decides: boolean) {
    const draft = starterProfile({ brokerage_per_order_paise: 2_000 } as Tariffs);
    useProfile.setState({
      draft: {
        ...draft,
        watcher: { ...draft.watcher, twenty_level_decides: decides } as WatcherSettings,
      },
    });
  }

  it("loads on, and is locked on while the 20-level book does not decide", () => {
    withDecides(false);
    render(<OrderControls />);
    const toggle = screen.getByLabelText("quote before orders on") as HTMLButtonElement;
    expect(toggle.disabled).toBe(true);
  });

  it("turns off once the 20-level book decides", async () => {
    withDecides(true);
    render(<OrderControls />);
    await userEvent.click(screen.getByLabelText("quote before orders on"));
    expect(
      (useProfile.getState().draft?.execution as ExecutionSettings).quote_before_orders,
    ).toBe(false);
  });
});
