import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import {
  Value,
  formatBytes,
  formatDuration,
  formatMetric,
  formatMillis,
} from "../../src/components/Value";

describe("the no-placeholder contract", () => {
  it("tells a waiting reading apart from one that was never built", () => {
    expect(formatMetric({ value: null, capability: "built" }).state).toBe("waiting");
    expect(formatMetric({ value: null, capability: "not_built" }).state).toBe(
      "not_built",
    );
    expect(formatMetric({ value: 0, capability: "built" }).state).toBe("measured");
  });

  it("renders a genuine zero as a number, never as a dash", () => {
    render(<Value metric={{ value: 0, capability: "built" }} />);
    expect(
      screen.getByText("0"),
      "a real zero must be shown; hiding it would make a dead feed look unmeasured",
    ).toBeInTheDocument();
  });

  it("renders an unbuilt reading as not built rather than zero", () => {
    render(<Value metric={{ value: null, capability: "not_built" }} />);
    expect(screen.getByText("not built")).toBeInTheDocument();
    expect(screen.queryByText("0")).toBeNull();
  });

  it("renders a waiting reading as a dash", () => {
    render(<Value metric={{ value: null, capability: "built" }} />);
    expect(screen.getByText("—")).toBeInTheDocument();
  });

  it("treats an absent metric as waiting rather than crashing", () => {
    render(<Value metric={null} />);
    expect(screen.getByText("—")).toBeInTheDocument();
  });

  it("formats bytes and durations the way an operator reads them", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");

    expect(formatDuration(45)).toBe("0m 45s");
    expect(formatDuration(3_600)).toBe("1h 00m");
    expect(formatDuration(90_061)).toBe("1d 1h 01m");
  });

  it("keeps milliseconds under a second and converts above it", () => {
    expect(formatMillis(0)).toBe("0 ms");
    expect(formatMillis(3)).toBe("3 ms");
    expect(formatMillis(999)).toBe("999 ms");
    expect(formatMillis(1_000)).toBe("1.00 s");
    expect(formatMillis(1_512)).toBe("1.51 s");
    expect(formatMillis(9_999)).toBe("10.00 s");
    expect(formatMillis(40_000)).toBe("40.0 s");
    expect(formatMillis(60_000)).toBe("1m 00s");
    expect(formatMillis(3_600_000)).toBe("60m 00s");
  });

  it("rounds a fractional millisecond rather than printing it raw", () => {
    expect(
      formatMillis(12.7),
      "a browser-measured latency arrives fractional and must not render as 12.7000001",
    ).toBe("13 ms");
  });
});
