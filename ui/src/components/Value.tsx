import type { Metric } from "../types/api";

export type Formatter<T> = (value: T) => string;

export function formatMetric<T>(
  metric: Metric<T> | null | undefined,
  format?: Formatter<T>,
): { text: string; state: "measured" | "waiting" | "not_built" } {
  if (metric === null || metric === undefined) {
    return { text: "—", state: "waiting" };
  }
  if (metric.capability === "not_built") {
    return { text: "not built", state: "not_built" };
  }
  if (metric.value === null) {
    return { text: "—", state: "waiting" };
  }
  return {
    text: format ? format(metric.value) : String(metric.value),
    state: "measured",
  };
}

export function Value<T>({
  metric,
  format,
  suffix,
}: {
  metric: Metric<T> | null | undefined;
  format?: Formatter<T>;
  suffix?: string;
}) {
  const { text, state } = formatMetric(metric, format);
  if (state === "not_built") {
    return <span className="value not-built">not built</span>;
  }
  if (state === "waiting") {
    return <span className="value waiting">—</span>;
  }
  return (
    <span className="value">
      {text}
      {suffix ? <span className="unit">{suffix}</span> : null}
    </span>
  );
}

export const integer = new Intl.NumberFormat("en-IN");

export const formatInteger = (value: number): string => integer.format(value);

export function formatBytes(value: number): string {
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  return `${(value / (1024 * 1024)).toFixed(1)} MB`;
}

function asSecondsOrMore(micros: number): string | null {
  if (micros < 1_000_000) return null;
  if (micros < 10_000_000) return `${(micros / 1_000_000).toFixed(2)} s`;
  if (micros < 60_000_000) return `${(micros / 1_000_000).toFixed(1)} s`;
  const minutes = Math.floor(micros / 60_000_000);
  const seconds = Math.round((micros % 60_000_000) / 1_000_000);
  return `${minutes}m ${String(seconds).padStart(2, "0")}s`;
}

export function formatMicros(value: number): string {
  if (value <= 0) return "0 ms";
  const large = asSecondsOrMore(value);
  if (large !== null) return large;
  if (value < 1_000) return `${Math.round(value)} µs`;
  if (value < 10_000) return `${(value / 1_000).toFixed(2)} ms`;
  if (value < 100_000) return `${(value / 1_000).toFixed(1)} ms`;
  return `${Math.round(value / 1_000)} ms`;
}

export function formatMillis(value: number): string {
  if (value <= 0) return "0 ms";
  return asSecondsOrMore(value * 1_000) ?? `${Math.round(value)} ms`;
}

export function formatDuration(seconds: number): string {
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  if (days > 0) return `${days}d ${hours}h ${String(minutes).padStart(2, "0")}m`;
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`;
  return `${minutes}m ${String(seconds % 60).padStart(2, "0")}s`;
}

const istClock = new Intl.DateTimeFormat("en-GB", {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hour12: false,
  timeZone: "Asia/Kolkata",
});

export function formatClock(atMs: number): string {
  return istClock.format(new Date(atMs));
}

export const NOT_BUILT: Metric<number> = { value: null, capability: "not_built" };

export const formatInstant = (atMs: number): string =>
  `${formatClock(atMs)}.${String(atMs % 1_000).padStart(3, "0")}`;
