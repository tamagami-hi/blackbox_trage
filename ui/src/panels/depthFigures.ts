import { formatBytes, formatInteger, formatMicros, formatMillis } from "../components/Value";
import type {
  DepthConnectionView,
  DepthFeedView,
  MarketDataView,
  Spread,
} from "../types/api";

export function booksLive(depth: DepthFeedView, market: MarketDataView): string {
  if (market.deep_books === 0) {
    return "none watched: no open box and no box near the gate wants the depth feed";
  }
  const live = `${formatInteger(depth.books_live)} of ${formatInteger(market.deep_books)} watched`;
  return depth.books_waiting === 0
    ? live
    : `${live}, ${formatInteger(depth.books_waiting)} waiting for a first book`;
}

export function updatesLine(depth: DepthFeedView, market: MarketDataView): string {
  if (depth.frames === 0) {
    return "nothing received yet";
  }
  return `${formatInteger(depth.updates_last_second)} in the last second, ${formatInteger(
    depth.contracts_updated_last_second,
  )} of ${formatInteger(market.deep_books)} contracts`;
}

export function oldestBook(depth: DepthFeedView): string {
  return depth.oldest_book_age_ms === null
    ? "no live book yet"
    : formatMillis(depth.oldest_book_age_ms);
}

export function lastRecovery(depth: DepthFeedView): string {
  return depth.last_recovery_ms === null
    ? "no depth socket has been lost and come back"
    : `${formatMillis(depth.last_recovery_ms)}, loss to first frame`;
}

function standing(connection: DepthConnectionView): string {
  if (!connection.open) {
    return "closed";
  }
  if (connection.quiet) {
    return `open, quiet: nothing for ${formatMillis(
      connection.frame_age_ms ?? 0,
    )}, left open, since an illiquid book can stay still`;
  }
  return "open";
}

export function connectionLine(connection: DepthConnectionView): string {
  const parts = [
    standing(connection),
    `${formatInteger(connection.instruments)} contracts`,
    connection.frame_age_ms === null
      ? "no frame yet"
      : `last frame ${formatMillis(connection.frame_age_ms)} ago`,
    `${formatInteger(connection.updates_last_second)} updates in the last second`,
    `${formatInteger(connection.frames)} frames, ${formatBytes(connection.bytes)}`,
    `${formatInteger(connection.connects)} opened, ${formatInteger(connection.losses)} lost`,
  ];
  if (connection.last_recovery_ms !== null) {
    parts.push(`back in ${formatMillis(connection.last_recovery_ms)}`);
  }
  const line = parts.join(", ");
  return connection.last_error === null ? line : `${line}: ${connection.last_error}`;
}

export function spreadLine(spread: Spread, upper: "p99" | "worst", none: string): string {
  if (spread.p50 === null) {
    return none;
  }
  const high = spread[upper];
  return `p50 ${formatMicros(spread.p50)}, ${upper} ${formatMicros(high ?? spread.p50)} (${formatInteger(
    spread.samples,
  )} measured)`;
}

export function diagnostics(market: MarketDataView, depth: DepthFeedView): [string, string][] {
  const counted: [string, number][] = [
    ["malformed", market.deep_malformed],
    ["length mismatches", market.deep_length_mismatch],
    ["unknown segments", market.deep_unknown_segment],
    ["out of price order", market.deep_unordered],
    ["for nothing watched", market.deep_unrouted],
    ["unsupported codes", market.deep_unsupported],
  ];
  const rows = counted
    .filter(([, count]) => count > 0)
    .map(([label, count]): [string, string] => [label, formatInteger(count)]);
  if (depth.last_text !== null) {
    rows.push(["last text message", depth.last_text]);
  }
  return rows;
}
