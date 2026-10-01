import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TradingDayControls } from "../../../src/box_arbitrage/controls/ExecutionControls";
import { resetProfileStore, useProfile } from "../../../src/box_arbitrage/stores/profile";
import { starterProfile } from "../../../src/box_arbitrage/stores/starter";
import type { ExecutionSettings } from "../../../src/types/api";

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
