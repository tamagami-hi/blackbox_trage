import { ScrollTable } from "../../components/ScrollTable";
import { formatClock, formatInteger } from "../../components/Value";
import { useEngine } from "../../stores/engine";
import type { ChargeCheck, RealTimeView } from "../../types/api";
import { Card } from "./EvaluationCards";

type Row = [string, string];

export function paceLine(intervalMs: number, coverMs: number): string {
  if (intervalMs === 0) {
    return "the selector has not run yet";
  }
  const seconds = (millis: number) => `${(millis / 1_000).toFixed(1)} s`;
  if (coverMs > 0 && coverMs >= intervalMs) {
    return `running every ${seconds(intervalMs)}: Margin Sense needs ${seconds(
      coverMs,
    )} to measure the boxes the last re-centre added`;
  }
  return `running every ${seconds(intervalMs)}, as set`;
}

export function UniverseCard() {
  const interval = useEngine((store) => store.snapshot?.evaluation.selector_interval_ms ?? 0);
  const cover = useEngine((store) => store.snapshot?.evaluation.selector_cover_ms ?? 0);
  const eligible = useEngine((store) => store.snapshot?.evaluation?.eligible_strikes ?? null);
  return (
    <Card
      title="Universe and selector"
      rows={eligible === null ? [] : [["eligible strikes", formatInteger(eligible)]]}
    >
      <p className="muted eval-note" aria-label="selector pace">
        {paceLine(interval, cover)}
      </p>
    </Card>
  );
}

function signedMillis(micros: number): string {
  const millis = micros / 1_000;
  return `${millis > 0 ? "+" : ""}${millis.toFixed(1)} ms`;
}

export function realTimeRows(real: RealTimeView, watched: number): Row[] | string {
  if (watched === 0) {
    return "no contract on the depth feed yet";
  }
  if (real.compared === 0 && real.depth_touches + real.main_touches === 0) {
    return "no contract has both its books live yet, so the feeds are not compared";
  }
  return [
    [
      "updates a second",
      `${formatInteger(real.depth_updates_last_second)} on 20 levels · ${formatInteger(
        real.main_updates_last_second,
      )} main`,
    ],
    [
      "touches missed",
      `${formatInteger(real.missed_by_depth)} by 20 levels · ${formatInteger(
        real.missed_by_main,
      )} by main`,
    ],
    ["median lead", real.lead_us.p50 === null ? "—" : signedMillis(real.lead_us.p50)],
  ];
}

export function RealTimeCard() {
  const real = useEngine((store) => store.snapshot?.feed.depth.real_time ?? null);
  const watched = useEngine((store) => store.snapshot?.feed.market_data.deep_books ?? 0);
  const rows = real === null ? "waiting for the engine" : realTimeRows(real, watched);
  return (
    <Card title="20-level real time" rows={typeof rows === "string" ? [] : rows}>
      {typeof rows === "string" ? <p className="muted eval-note">{rows}</p> : null}
    </Card>
  );
}

export function OrdersCard() {
  const execution = useEngine((store) => store.snapshot?.execution ?? null);
  if (execution === null) {
    return null;
  }
  return (
    <Card
      title="Orders today"
      rows={[
        ["refused at the quote", formatInteger(execution.entries_refused_quote)],
        ["retries", formatInteger(execution.retries)],
        ["rewinds", formatInteger(execution.rewinds)],
        ["unquoted", formatInteger(execution.entries_unquoted + execution.exits_unquoted)],
        ["margin unmeasured", formatInteger(execution.entries_margin_unmeasured)],
      ]}
    />
  );
}

function seconds(ms: number): string {
  return `${(ms / 1000).toFixed(2)} s`;
}

export function ExitsCard() {
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);
  const fastest = useEngine((store) => store.snapshot?.execution.fastest_round_trip_ms ?? null);
  if (watcher === null) {
    return null;
  }
  return (
    <Card
      title="Exits"
      rows={[
        ["waiting out the hold", formatInteger(watcher.exits_waiting_hold)],
        ["deferred by the hold", formatInteger(watcher.exits_deferred_by_hold)],
        ["waiting for the pre-quote", formatInteger(watcher.exits_awaiting_prequote)],
        ["fastest round trip", fastest === null ? "—" : seconds(fastest)],
      ]}
    />
  );
}

export function checkSummary(check: ChargeCheck | null): string {
  if (check === null) {
    return "published rates, not yet reconciled: no live trade has been checked against Dhan's Trade History";
  }
  if (check.live_orders === 0) {
    return `published rates: no live order on ${check.day}, so there is nothing to check; paper has none`;
  }
  if (check.orders_compared === 0) {
    return `${check.orders_waiting} live orders wait for Dhan's Trade History; read again after the next box closes or after 15:30`;
  }
  const waiting =
    check.orders_waiting === 0 ? "" : `; ${check.orders_waiting} still wait for Dhan's Trade History`;
  return `${check.orders_compared} of ${check.live_orders} live orders on ${check.day} compared with Dhan's Trade History at ${formatClock(check.checked_at_ms)}${waiting}`;
}

export function ChargesCard() {
  const check = useEngine((store) => store.snapshot?.charges ?? null);
  return (
    <Card title="Charges against Dhan" rows={[]}>
      <p className="muted eval-note">{checkSummary(check)}</p>
      {check?.failure === null || check === null ? null : (
        <p className="error eval-note">the last check failed: {check.failure}</p>
      )}
      {check === null || check.heads.length === 0 ? null : (
        <ScrollTable className="tariffs" rows={check.heads.length}>
          <thead>
            <tr>
              <th>charge</th>
              <th>engine</th>
              <th>Dhan</th>
              <th>difference</th>
              <th>Dhan implies</th>
            </tr>
          </thead>
          <tbody>
            {check.heads.map((head) => (
              <tr key={head.head}>
                <td>{head.head}</td>
                <td>{head.engine}</td>
                <td>{head.dhan}</td>
                <td className={head.matches ? undefined : "error"}>{head.difference}</td>
                <td>{head.matches ? "matches" : (head.implied ?? "—")}</td>
              </tr>
            ))}
          </tbody>
        </ScrollTable>
      )}
    </Card>
  );
}
