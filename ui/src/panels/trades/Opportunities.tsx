import { Panel } from "../../components/Panel";
import { formatClock, formatInteger } from "../../components/Value";
import type { OpportunitiesView } from "../../types/api";
import { pnlClass } from "./Cycles";
import { newestFirst } from "./newest";

export function Opportunities({
  view,
  today,
}: {
  view: OpportunitiesView;
  today: boolean;
}) {
  const current = view.rows.filter((row) => row.in_latest_pass).length;
  return (
    <Panel
      title="Opportunities by underlying"
      span={12}
      tone="telemetry"
      aside={
        <span className="muted">
          {current} qualifying now · {view.underlyings} this session
        </span>
      }
    >
      {!today ? (
        <p className="muted">
          detections are kept for the running session only; choose today to see them
        </p>
      ) : view.rows.length === 0 ? (
        <p className="muted">no box has cleared the entry gate this session</p>
      ) : (
        <div className="box-table-wrap">
          <table className="box-table">
            <thead>
              <tr>
                <th>underlying</th>
                <th>best box</th>
                <th className="num">qualifying</th>
                <th className="num">detections</th>
                <th className="num">last net</th>
                <th className="num">best net</th>
                <th>first seen</th>
                <th>last seen</th>
                <th>status</th>
              </tr>
            </thead>
            <tbody>
              {newestFirst(view.rows, (row) => row.last_seen_ms).map((row) => (
                <tr
                  key={`${row.symbol}|${row.expiry}`}
                  className={row.in_latest_pass ? "box-row--eligible" : undefined}
                >
                  <td>
                    <span className="box-sym">{row.symbol}</span>
                    <div className="box-dim">{row.expiry}</div>
                  </td>
                  <td>{row.best_box}</td>
                  <td className="num">{formatInteger(row.qualified_last)}</td>
                  <td className="num box-dim">{formatInteger(row.detections)}</td>
                  <td className={`num ${pnlClass(row.last_net)}`}>{row.last_net}</td>
                  <td className={`num box-net ${pnlClass(row.best_net)}`}>{row.best_net}</td>
                  <td className="box-dim">{formatClock(row.first_seen_ms)}</td>
                  <td className="box-dim">{formatClock(row.last_seen_ms)}</td>
                  <td>
                    <span
                      className={`box-status ${row.in_latest_pass ? "box-status--eligible" : ""}`}
                    >
                      {row.in_latest_pass ? "qualifying" : "earlier"}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Panel>
  );
}
