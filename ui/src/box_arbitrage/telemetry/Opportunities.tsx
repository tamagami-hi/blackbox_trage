import { Panel } from "../../components/Panel";
import { formatClock, formatInteger } from "../../components/Value";
import type { OpportunitiesView } from "../../types/api";
import { pnlClass } from "./Cycles";
import { ScrollTable, TELEMETRY_ROWS } from "../../components/ScrollTable";

const STATUS_CLASS: Record<string, string> = {
  proposed: "box-status--eligible",
  "in flight": "box-status--eligible",
};

function share(percent: number | null): string {
  return percent === null ? "—" : `${percent}%`;
}

export function Opportunities({
  view,
  today,
}: {
  view: OpportunitiesView;
  today: boolean;
}) {
  return (
    <Panel
      title="Qualifying now"
      span={12}
      tone="telemetry"
      aside={
        <span className="muted">
          {view.qualifying} qualifying{view.near > 0 ? `, ${view.near} near` : ""} on the latest pass
          {view.pass_at_ms === 0 ? "" : ` · ${formatClock(view.pass_at_ms)}`}
        </span>
      }
    >
      {!today ? (
        <p className="muted">
          the table holds the boxes qualifying on the engine's latest pass; choose today to see
          them
        </p>
      ) : view.rows.length === 0 ? (
        <p className="muted">
          nothing qualifies: {view.empty_reason ?? "the engine has not reported a pass yet"}
        </p>
      ) : (
          <ScrollTable
            className="box-table"
            rows={view.rows.length}
            framed
            visibleRows={TELEMETRY_ROWS}
          >
            <thead>
              <tr>
                <th>underlying</th>
                <th>box</th>
                <th className="num">quantity</th>
                <th className="num">qualifying</th>
                <th className="num">expected net</th>
                <th className="num">of gate</th>
                <th className="num">gross edge</th>
                <th className="num">margin</th>
                <th>qualifying since</th>
                <th>status</th>
              </tr>
            </thead>
            <tbody>
              {view.rows.map((row) => (
                <tr
                  key={`${row.symbol}|${row.expiry}|${row.best_box}|${row.direction}`}
                  className={row.status === "proposed" ? "box-row--eligible" : undefined}
                >
                  <td>
                    <span className="box-sym">{row.symbol}</span>
                    <div className="box-dim">{row.expiry}</div>
                  </td>
                  <td>
                    {row.best_box}
                    <div className="box-dim">{row.direction}</div>
                  </td>
                  <td className="num box-dim">{formatInteger(row.quantity)}</td>
                  <td className="num">{formatInteger(row.qualified)}</td>
                  <td className={`num box-net ${pnlClass(row.expected_net)}`}>
                    {row.expected_net}
                  </td>
                  <td className="num box-dim">{share(row.share_of_gate_percent)}</td>
                  <td className="num box-dim">{row.gross_edge}</td>
                  <td className="num box-dim">{row.margin_required}</td>
                  <td className="box-dim">{formatClock(row.qualifying_since_ms)}</td>
                  <td>
                    <span className={`box-status ${STATUS_CLASS[row.status] ?? ""}`}>
                      {row.status}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </ScrollTable>
      )}
    </Panel>
  );
}
