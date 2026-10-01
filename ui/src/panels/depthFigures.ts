import { formatInteger, formatMicros, formatMillis } from "../components/Value";
import type {
  DepthConnectionView,
  DepthFeedView,
  MarketDataView,
  SocketBudgetView,
  SocketRow,
  Spread,
} from "../types/api";

type Row = [string, string];

export function socketsLine(depth: DepthFeedView): string {
  const open = depth.connections.filter((connection) => connection.open).length;
  const line = `${formatInteger(open)} open of ${formatInteger(depth.ceiling)}`;
  return depth.shed === 0
    ? line
    : `${line} · ${formatInteger(depth.shed)} given up (code ${depth.last_shed_code ?? "?"})`;
}

export function booksLive(depth: DepthFeedView, market: MarketDataView): string {
  if (market.deep_books === 0) {
    return "none wanted";
  }
  const live = `${formatInteger(depth.books_live)} of ${formatInteger(market.deep_books)}`;
  return depth.books_waiting === 0
    ? live
    : `${live} · ${formatInteger(depth.books_waiting)} waiting`;
}

export function updatesLine(depth: DepthFeedView): string {
  if (depth.frames === 0) {
    return "none yet";
  }
  return `${formatInteger(depth.updates_last_second)} on ${formatInteger(
    depth.contracts_updated_last_second,
  )} contracts`;
}

export function oldestBook(depth: DepthFeedView): string {
  return depth.oldest_book_age_ms === null ? "—" : formatMillis(depth.oldest_book_age_ms);
}

export function spreadLine(spread: Spread, upper: "p99" | "worst"): string {
  if (spread.p50 === null) {
    return "—";
  }
  return `${formatMicros(spread.p50)} · ${upper} ${formatMicros(spread[upper] ?? spread.p50)}`;
}

export function connectionLine(connection: DepthConnectionView): string {
  if (!connection.open) {
    return connection.losses === 0 ? "closed" : `closed · ${formatInteger(connection.losses)} lost`;
  }
  const age =
    connection.frame_age_ms === null ? "no frame yet" : `${formatMillis(connection.frame_age_ms)} ago`;
  const parts = [
    connection.quiet ? "open, quiet" : "open",
    `${formatInteger(connection.instruments)} contracts`,
    `${formatInteger(connection.updates_last_second)}/s`,
    age,
  ];
  if (connection.losses > 0) {
    parts.push(`${formatInteger(connection.losses)} lost`);
  }
  const line = parts.join(" · ");
  return connection.last_error === null ? line : `${line} · ${connection.last_error}`;
}

export function problems(market: MarketDataView, depth: DepthFeedView): Row[] {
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
    .map(([label, count]): Row => [label, formatInteger(count)]);
  if (depth.last_text !== null) {
    rows.push(["Dhan said", depth.last_text]);
  }
  return rows;
}

export function slotLine(row: SocketRow): string {
  if (row.held_ms_left !== null) {
    return `${row.standing} · held ${formatInteger(Math.ceil(row.held_ms_left / 1_000))}s`;
  }
  return row.counts === 0 ? "free" : row.standing;
}

export function budgetRows(sockets: SocketBudgetView): Row[] {
  const rows: Row[] = [
    ["counted", `${formatInteger(sockets.counted)} of ${formatInteger(sockets.ceiling)}`],
    ...sockets.rows.map((row): Row => [row.socket, slotLine(row)]),
  ];
  if (sockets.waits > 0) {
    rows.push(["waits", `${formatInteger(sockets.waits)} reconnects waited for a slot`]);
  }
  if (sockets.gave_way > 0) {
    const now =
      sockets.giving_way.length === 0
        ? ""
        : ` · ${sockets.giving_way.map((slot) => `slot ${slot}`).join(", ")} now`;
    rows.push(["gave way", `${formatInteger(sockets.gave_way)} depth sockets closed for a reconnect${now}`]);
  }
  if (sockets.unconfirmed_closes > 0) {
    rows.push(["unconfirmed closes", `${formatInteger(sockets.unconfirmed_closes)} counted as held`]);
  }
  rows.push([
    "held rule",
    `a socket lost without a clean close counts ${formatInteger(
      Math.round(sockets.held_millis / 1_000),
    )}s (${sockets.held_evidence})`,
  ]);
  return rows;
}
