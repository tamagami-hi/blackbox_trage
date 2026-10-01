import { memo } from "react";
import { Panel } from "../components/Panel";
import { Value, formatClock, formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { CategoryRow, LimitRow } from "../types/api";
import { ScrollTable } from "../components/ScrollTable";

const NEAR = 0.8;

export function throttleCell(row: CategoryRow): string {
  if (row.throttled_today === 0) {
    return "none";
  }
  const paused = row.pauses ? "" : ", not paused";
  return `${formatInteger(row.throttled_today)}${paused}`;
}

function Category({ row }: { row: CategoryRow }) {
  const near = row.busiest_second >= row.per_second * NEAR;
  return (
    <tr data-near={near && row.throttled_today === 0} data-full={row.throttled_today > 0}>
      <td>{row.category}</td>
      <td className="n">{formatInteger(row.granted_today)}</td>
      <td className="n">{`${formatInteger(row.busiest_second)} of ${formatInteger(row.per_second)}`}</td>
      <td className="n">{throttleCell(row)}</td>
      <td className="n">
        {row.last_throttled_at_ms === null ? "—" : formatClock(row.last_throttled_at_ms)}
      </td>
    </tr>
  );
}

export function usage(row: LimitRow): number | null {
  if (!row.depletes) {
    return null;
  }
  if (row.used.capability === "not_built" || row.used.value === null) {
    return null;
  }
  if (row.cap <= 0) {
    return null;
  }
  return Math.min(row.used.value / row.cap, 1);
}

function Row({ row }: { row: LimitRow }) {
  const fraction = usage(row);
  const near = fraction !== null && fraction >= NEAR && fraction < 1;
  const full = fraction !== null && fraction >= 1;

  return (
    <tr data-near={near} data-full={full}>
      <td>
        {row.label}
        {fraction === null ? null : (
          <div className="bar" data-near={near} data-full={full}>
            <i style={{ width: `${Math.round(fraction * 100)}%` }} />
          </div>
        )}
      </td>
      <td className="n">
        <Value metric={row.used} format={formatInteger} />
      </td>
      <td className="n">{formatInteger(row.cap)}</td>
      <td>{row.window}</td>
    </tr>
  );
}

export const Limits = memo(function Limits() {
  const limits = useEngine((store) => store.snapshot?.metrics?.limits ?? null);

  return (
    <Panel title="Limits" span={12} tone="telemetry">
      {limits === null ? (
        <p className="muted">waiting for the engine</p>
      ) : (
        <>
          <ScrollTable className="limits" rows={limits.rows.length}>
            <thead>
              <tr>
                <th>limit</th>
                <th className="n">used</th>
                <th className="n">cap</th>
                <th>window</th>
              </tr>
            </thead>
            <tbody>
              {limits.rows.map((row) => (
                <Row key={row.key} row={row} />
              ))}
            </tbody>
          </ScrollTable>
          <ScrollTable className="limits" rows={limits.categories.length}>
            <thead>
              <tr>
                <th>Dhan REST category</th>
                <th className="n">calls today</th>
                <th className="n">busiest second</th>
                <th className="n">429s today</th>
                <th className="n">last 429</th>
              </tr>
            </thead>
            <tbody>
              {limits.categories.map((row) => (
                <Category key={row.category} row={row} />
              ))}
            </tbody>
          </ScrollTable>
          <dl className="facts" style={{ marginTop: "0.625rem" }}>
            <dt>order polls</dt>
            <dd>
              <Value metric={limits.order_polls} format={formatInteger} />
            </dd>
            <dt>REST calls today</dt>
            <dd>
              <Value metric={limits.total_polls} format={formatInteger} />
            </dd>
            <dt>busiest order second today</dt>
            <dd>{formatInteger(limits.orders_busiest_second)}</dd>
            <dt>pause after a 429</dt>
            <dd>{limits.throttle_pause}</dd>
            <dt>trading day</dt>
            <dd>{limits.trading_day}</dd>
            {limits.telegram_failure === null ? null : (
              <>
                <dt>last Telegram failure</dt>
                <dd className="error">{limits.telegram_failure}</dd>
              </>
            )}
          </dl>
        </>
      )}
    </Panel>
  );
});
