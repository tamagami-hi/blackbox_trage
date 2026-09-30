import { Facts, Group } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import type { BoxMarkView, TradeCycle, TradeOrder } from "../../types/api";
import { newestFirst } from "./newest";
import { ScrollTable } from "../../components/ScrollTable";

const clock = (atMs: number | null): string => (atMs === null ? "—" : formatInstant(atMs));

function Orders({ rows }: { rows: TradeOrder[] }) {
  return (
    <Group label="Orders per leg">
        <ScrollTable className="box-table" rows={rows.length} order="newest first" framed>
        <thead>
          <tr>
            <th>phase · leg</th>
            <th>side</th>
            <th className="num">limit</th>
            <th className="num">filled</th>
            <th className="num">average</th>
            <th>status</th>
            <th>correlation · broker ref</th>
            <th>sent · acknowledged</th>
          </tr>
        </thead>
        <tbody>
          {newestFirst(rows, (row) => row.dispatched_at_ms).map((row) => (
            <tr key={`${row.phase}-${row.role}`}>
              <td>
                {row.phase} · {row.role}
                <div className="muted">security {row.security_id}</div>
              </td>
              <td>{row.side}</td>
              <td className="num">{row.limit}</td>
              <td className="num">
                {row.filled_units} of {row.quantity_units}
              </td>
              <td className="num">{row.average_price ?? "—"}</td>
              <td>
                {row.status}
                {row.rejection === null ? null : <div className="error">{row.rejection}</div>}
              </td>
              <td>
                {row.correlation ?? "—"}
                <div className="muted">{row.broker_ref ?? "no broker ref"}</div>
              </td>
              <td>
                {clock(row.dispatched_at_ms)}
                <div className="muted">{clock(row.acknowledged_at_ms)}</div>
              </td>
            </tr>
          ))}
        </tbody>
      </ScrollTable>
    </Group>
  );
}

function ToExit({ mark }: { mark: BoxMarkView | null }) {
  if (mark === null || mark.unpriced_reason !== null) {
    return null;
  }
  return (
    <Group label="How close it is to exiting">
      <Facts
        tight
        rows={[
          ["closing credit now", mark.closing_credit ?? "—"],
          ["profit target", mark.profit_target ?? "—"],
          ["convergence threshold", mark.convergence_threshold ?? "—"],
          ["minimum exit net", mark.minimum_exit_net ?? "—"],
        ]}
      />
    </Group>
  );
}

export function CycleDetail({
  cycle,
  mark = null,
}: {
  cycle: TradeCycle;
  mark?: BoxMarkView | null;
}) {
  return (
    <div className="trade-detail">
      <ToExit mark={mark} />
      <Facts
        tight
        rows={[
          ["intent", cycle.intent],
          ["mode", cycle.mode],
          ["gross edge at detection", cycle.gross_edge],
          ["margin", `${cycle.margin} · ${cycle.margin_basis}`],
          ["rate card", cycle.rate_card_version],
          [
            "profile revision",
            cycle.profile_revision === null ? "none recorded" : `r${cycle.profile_revision}`,
          ],
          [
            "box versus broker",
            cycle.mode === "live"
              ? "not built: the delta needs live fills and a reconciled reference"
              : "paper: there is no broker fill to compare against",
          ],
        ]}
      />
      {cycle.detail === null ? null : <p className="muted">{cycle.detail}</p>}
      <Orders rows={cycle.orders} />
      <Group label="Timeline">
          <ScrollTable className="box-table" rows={cycle.steps.length} order="newest first" framed>
            <tbody>
              {newestFirst(cycle.steps, (step) => step.seq).map((step) => (
                <tr key={step.seq}>
                  <td>{formatInstant(step.at_ms)}</td>
                  <td>{step.kind}</td>
                  <td>{step.detail}</td>
                </tr>
              ))}
            </tbody>
          </ScrollTable>
      </Group>
    </div>
  );
}
