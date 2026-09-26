import { Panel } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import type { PostbackDay } from "../../types/api";
import { newestFirst } from "./newest";

export function Postbacks({ postbacks }: { postbacks: PostbackDay }) {
  return (
    <Panel
      title="Broker postbacks"
      span={12}
      tone="telemetry"
      aside={
        <span className="muted">
          {postbacks.total} received · {postbacks.unreadable} unreadable
        </span>
      }
    >
      {postbacks.rows.length === 0 ? (
        <p className="muted">Dhan sent no order update on this day</p>
      ) : (
        <div className="box-table-wrap">
          <table className="box-table">
            <thead>
              <tr>
                <th>received</th>
                <th>order id</th>
                <th>correlation</th>
                <th>status</th>
                <th>body</th>
              </tr>
            </thead>
            <tbody>
              {newestFirst(postbacks.rows, (row) => row.received_at_ms).map((row, at) => (
                <tr key={`${row.received_at_ms ?? "unknown"}-${at}`}>
                  <td>{row.received_at_ms === null ? "—" : formatInstant(row.received_at_ms)}</td>
                  <td>{row.order_id ?? "—"}</td>
                  <td>{row.correlation_id ?? "—"}</td>
                  <td>{row.readable ? (row.status ?? "—") : "unreadable"}</td>
                  <td>
                    <details>
                      <summary>
                        {row.bytes} bytes{row.source === null ? "" : ` from ${row.source}`}
                      </summary>
                      <pre className="trade-body">{row.body}</pre>
                    </details>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {postbacks.total > postbacks.rows.length ? (
        <p className="muted">
          showing the newest {postbacks.rows.length} of {postbacks.total}
        </p>
      ) : null}
    </Panel>
  );
}
