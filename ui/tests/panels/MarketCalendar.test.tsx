import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../src/api/client";
import { SpecialHolidays, SpecialSessions } from "../../src/panels/MarketCalendar";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { snapshot } from "../support/factories";

function publish(holidays: string[], sessions: { day: string; opens_minute: number; closes_minute: number }[]) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ calendar: { holidays, sessions, file_holidays: 14 } }),
    });
  });
}

describe("the special market calendar", () => {
  beforeEach(() => resetEngine());
  afterEach(() => vi.restoreAllMocks());

  it("adds a holiday for the date picked and lists what the engine holds", async () => {
    const added = vi.spyOn(api, "addHoliday").mockResolvedValue({ saved: true });
    publish(["2026-11-09"], []);
    render(<SpecialHolidays />);

    expect(screen.getByRole("list", { name: "special holidays" })).toHaveTextContent("2026-11-09");
    expect(screen.getByText(/14 more come from the holidays file/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("holiday date"), "2026-12-25");
    await userEvent.click(screen.getByRole("button", { name: "Add holiday" }));

    expect(added).toHaveBeenCalledWith("2026-12-25");
  });

  it("adds a trading day with its own open and close and says why the engine refused one", async () => {
    const added = vi
      .spyOn(api, "addSession")
      .mockRejectedValue(new Error('{"saved":false,"detail":"2026-11-08 is a special holiday; remove that first"}'));
    publish([], [{ day: "2026-11-07", opens_minute: 18 * 60 + 15, closes_minute: 19 * 60 + 15 }]);
    render(<SpecialSessions />);

    expect(screen.getByRole("list", { name: "special trading days" })).toHaveTextContent(
      "2026-11-07 · 18:15–19:15",
    );
    await userEvent.type(screen.getByLabelText("session date"), "2026-11-08");
    await userEvent.click(screen.getByRole("button", { name: "Add trading day" }));

    expect(added).toHaveBeenCalledWith("2026-11-08", 9 * 60 + 15, 15 * 60 + 30);
    await waitFor(() =>
      expect(screen.getByText("2026-11-08 is a special holiday; remove that first")).toBeInTheDocument(),
    );
  });

  it("removes a day from the special calendar", async () => {
    const removed = vi.spyOn(api, "removeCalendarDay").mockResolvedValue({ saved: true });
    publish(["2026-11-09"], []);
    render(<SpecialHolidays />);
    await userEvent.click(screen.getByRole("button", { name: "remove 2026-11-09" }));
    expect(removed).toHaveBeenCalledWith("2026-11-09");
  });
});
