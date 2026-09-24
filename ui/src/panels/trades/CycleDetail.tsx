import { Facts, Group } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import type { TradeCycle, TradeOrder } from "../../types/api";

const clock = (atMs: number | null): string => (atMs === null ? "—" : formatInstant(atMs));

function Orders({ rows }: { rows: TradeOrder[] }) {
  return (
    <Group label="Orders per leg">
      <table className="limits">
        <thead>
          <tr>
            <th>phase · leg</th>
            <th>side</th>
            <th className="n">limit</th>
            <th className="n">filled</th>
            <th className="n">average</th>
            <th>status</th>
            <th>correlation · broker ref</th>
            <th>sent · acknowledged</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={`${row.phase}-${row.role}`}>
              <td>
                {row.phase} · {row.role}
                <div className="muted">security {row.security_id}</div>
              </td>
              <td>{row.side}</td>
              <td className="n">{row.limit}</td>
              <td className="n">
                {row.filled_units} of {row.quantity_units}
              </td>
              <td className="n">{row.average_price ?? "—"}</td>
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
      </table>
    </Group>
  );
}

export function CycleDetail({ cycle }: { cycle: TradeCycle }) {
  return (
    <div className="trade-detail">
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
        <table className="limits">
          <tbody>
            {cycle.steps.map((step) => (
              <tr key={step.seq}>
                <td>{formatInstant(step.at_ms)}</td>
                <td>{step.kind}</td>
                <td>{step.detail}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Group>
    </div>
  );
}
