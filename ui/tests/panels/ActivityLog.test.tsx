import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { ActivityLog, weekdayOf } from "../../src/panels/ActivityLog";
import { api } from "../../src/api/client";
import { resetEngine } from "../../src/stores/engine";

function days(count: number): string[] {
  return Array.from({ length: count }, (_, index) => `2026-09-${22 - index}`);
}

describe("the activity log", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("names the weekday of a day the engine journalled", () => {
    expect(weekdayOf("2026-09-22")).toBe("Tuesday");
    expect(weekdayOf("2026-09-20")).toBe("Sunday");
    expect(weekdayOf("not-a-day")).toBe("");
  });

  it("keeps every retained day in one scrollable list", async () => {
    vi.spyOn(api, "activity").mockResolvedValue({
      days: days(7),
      retention_days: 7,
    });

    render(<ActivityLog />);

    await waitFor(() => {
      expect(screen.getByText(/2026-09-22/)).toBeInTheDocument();
    });

    const summary = screen.getByText(/2026-09-16/);
    const list = summary.closest(".log-days");
    expect(
      list,
      "a seventh day must live inside the scroll container, not run off the panel",
    ).not.toBeNull();
    expect(list?.querySelectorAll(".log-day")).toHaveLength(7);
  });

  it("renders no scroll container at all when nothing is journalled", async () => {
    vi.spyOn(api, "activity").mockResolvedValue({ days: [], retention_days: 7 });

    const view = render(<ActivityLog />);

    await waitFor(() => {
      expect(screen.getByText("nothing yet this session")).toBeInTheDocument();
    });
    expect(view.container.querySelector(".log-days")).toBeNull();
    expect(screen.getByText("no journal days on disk yet")).toBeInTheDocument();
  });

  it("puts today's live log on the left and the day-by-day history on the right", async () => {
    vi.spyOn(api, "activity").mockResolvedValue({ days: days(2), retention_days: 7 });

    const view = render(<ActivityLog />);

    await waitFor(() => {
      expect(screen.getByText(/2026-09-22/)).toBeInTheDocument();
    });
    const halves = view.container.querySelectorAll(".log-split > section");
    expect(halves).toHaveLength(2);
    expect(halves[0]?.textContent).toContain("Today, as it happens");
    expect(halves[1]?.querySelectorAll(".log-day")).toHaveLength(2);
  });
});
