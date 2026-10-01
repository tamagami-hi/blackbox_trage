import { useState } from "react";
import { Panel } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import type { PostbackDay, PostbackRow } from "../../types/api";
import { newestFirst } from "./newest";
import { ScrollTable, TELEMETRY_ROWS } from "../../components/ScrollTable";

function boxAndLeg(row: PostbackRow): string {
  if (row.box_intent !== null) {
    return row.leg === null ? row.box_intent : `${row.box_intent} · ${row.leg}`;
  }
  return row.correlation_id ?? "—";
}

function filledOf(row: PostbackRow): string {
  if (row.filled === null && row.quantity === null) {
    return "—";
  }
  return `${row.filled ?? "—"} of ${row.quantity ?? "—"}`;
}

function priceOf(row: PostbackRow): string {
  if (row.average !== null) {
    return `${row.average} avg`;
  }
  return row.price ?? "—";
}

export function Postbacks({ postbacks }: { postbacks: PostbackDay }) {
  const [opened, setOpened] = useState(0);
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
          <ScrollTable
            className="box-table"
            rows={postbacks.rows.length}
            order="newest first"
            framed
            visibleRows={TELEMETRY_ROWS}
            grown={opened > 0}
          >
            <thead>
              <tr>
                <th>received</th>
                <th>box and leg</th>
                <th>contract</th>
                <th>side</th>
                <th>status</th>
                <th>filled</th>
                <th>price</th>
                <th>error</th>
                <th>body</th>
              </tr>
            </thead>
            <tbody>
              {newestFirst(postbacks.rows, (row) => row.received_at_ms).map((row, at) => (
                <tr key={`${row.received_at_ms ?? "unknown"}-${at}`}>
                  <td>{row.received_at_ms === null ? "—" : formatInstant(row.received_at_ms)}</td>
                  <td>{boxAndLeg(row)}</td>
                  <td>{row.contract ?? "—"}</td>
                  <td>{row.side ?? "—"}</td>
                  <td>{row.readable ? (row.status ?? "—") : `unreadable, ${row.bytes} bytes`}</td>
                  <td>{filledOf(row)}</td>
                  <td>{priceOf(row)}</td>
                  <td>{row.error ?? "—"}</td>
                  <td>
                    <details
                      onToggle={(event) => {
                        const isOpen = event.currentTarget.open;
                        setOpened((count) => count + (isOpen ? 1 : -1));
                      }}
                    >
                      <summary>
                        {row.order_id === null ? "" : `order ${row.order_id} · `}
                        {row.bytes} bytes{row.source === null ? "" : ` from ${row.source}`}
                      </summary>
                      <pre className="trade-body">{row.body}</pre>
                    </details>
                  </td>
                </tr>
              ))}
            </tbody>
          </ScrollTable>
      )}
      {postbacks.total > postbacks.rows.length ? (
        <p className="muted">
          showing the newest {postbacks.rows.length} of {postbacks.total}
        </p>
      ) : null}
    </Panel>
  );
}
