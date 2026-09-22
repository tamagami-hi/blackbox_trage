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

export function formatMillis(value: number): string {
  if (value < 1_000) return `${integer.format(Math.round(value))} ms`;
  if (value < 60_000) return `${(value / 1_000).toFixed(value < 10_000 ? 2 : 1)} s`;
  const minutes = Math.floor(value / 60_000);
  const seconds = Math.round((value % 60_000) / 1_000);
  return `${minutes}m ${String(seconds).padStart(2, "0")}s`;
}

export function formatDuration(seconds: number): string {
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  if (days > 0) return `${days}d ${hours}h ${String(minutes).padStart(2, "0")}m`;
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`;
  return `${minutes}m ${String(seconds % 60).padStart(2, "0")}s`;
}

export function formatClock(atMs: number): string {
  return new Date(atMs).toLocaleTimeString("en-GB", { hour12: false });
}
