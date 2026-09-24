import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import {
  Value,
  formatClock,
  formatInstant,
  formatBytes,
  formatDuration,
  formatMetric,
  formatMicros,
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

  it("adapts a microsecond reading across every scale it can land on", () => {
    expect(formatMicros(0)).toBe("0 ms");
    expect(
      formatMicros(40),
      "a forty microsecond gap is the interesting case; as milliseconds it reads zero",
    ).toBe("40 µs");
    expect(formatMicros(940)).toBe("940 µs");
    expect(formatMicros(1_000)).toBe("1.00 ms");
    expect(formatMicros(1_512)).toBe("1.51 ms");
    expect(formatMicros(12_700)).toBe("12.7 ms");
    expect(formatMicros(250_000)).toBe("250 ms");
    expect(formatMicros(1_000_060)).toBe("1.00 s");
    expect(formatMicros(40_000_000)).toBe("40.0 s");
    expect(formatMicros(90_000_000)).toBe("1m 30s");
  });

  it("never shows a sub-millisecond reading as a bare zero", () => {
    for (const micros of [1, 40, 500, 999]) {
      expect(
        formatMicros(micros).endsWith("µs"),
        `${micros} µs must keep its unit rather than collapse to 0 ms`,
      ).toBe(true);
    }
  });
});

describe("the clock", () => {
  it("reads in IST wherever the browser is, so every panel agrees with the timeline", () => {
    expect(formatClock(0)).toBe("05:30:00");
    expect(formatInstant(1_790_000_000_123)).toMatch(/^\d{2}:\d{2}:\d{2}\.123$/);
    expect(formatClock(Date.UTC(2026, 8, 24, 9, 45, 7))).toBe("15:15:07");
  });
});
