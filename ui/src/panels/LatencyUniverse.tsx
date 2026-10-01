import { memo } from "react";
import { Hint } from "../components/Hint";
import { Panel } from "../components/Panel";
import { NOT_BUILT, Value, formatInteger, formatMicros } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { LatencyView, Measurement, Metric } from "../types/api";
import { ScrollTable } from "../components/ScrollTable";


function measured(millis: number | null): Metric<number> {
  return {
    value: millis === null ? null : millis * 1_000,
    capability: "built",
  };
}

function stages(latency: LatencyView, frontend: Measurement): [string, Measurement[]][] {
  return [
    ["Feed", [latency.sweep_interval, latency.frame_interval]],
    ["Selector", [latency.selector_pass]],
    ["Margin Sense", [latency.margin_sweep, latency.margin_call]],
    ["Watcher", [latency.universe_scan]],
    ["Pre-trade quote", [latency.quote_call, latency.quote_call_with_spots]],
    [
      "Executioner",
      [
        latency.backend,
        latency.order_dispatch,
        latency.order_acknowledged,
        latency.order_first_fill,
        latency.order_final_fill,
      ],
    ],
    ["Console", [frontend]],
    ["End to end", [latency.tick_to_signal, latency.tick_to_established]],
  ];
}

function Row({ row }: { row: Measurement }) {
  return (
    <tr>
      <td>{row.label}</td>
      <td>
        <Value metric={row.last} format={formatMicros} />
      </td>
      <td>
        <Value metric={row.p50} format={formatMicros} />
      </td>
      <td>
        <Value metric={row.p99} format={formatMicros} />
      </td>
      <td>
        {row.samples === 0 ? (
          <span className="value waiting">—</span>
        ) : (
          formatInteger(row.samples)
        )}
      </td>
    </tr>
  );
}

export const LatencyUniverse = memo(function LatencyUniverse() {
  const latency = useEngine(
    (store) => store.snapshot?.metrics?.latency ?? null,
  );
  const frontendLast = useEngine((store) => store.frontendLastMs);
  const frontendP50 = useEngine((store) => store.frontendP50Ms);
  const frontendP99 = useEngine((store) => store.frontendP99Ms);
  const frontendSamples = useEngine((store) => store.frontendSamples);

  if (latency === null) {
    return (
      <Panel title="Latency" span={6}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const frontend: Measurement = {
    label: "frontend update",
    last: measured(frontendLast),
    p50: measured(frontendP50),
    p95: NOT_BUILT,
    p99: measured(frontendP99),
    max: NOT_BUILT,
    samples: frontendSamples,
  };

  const grouped = stages(latency, frontend);
  const measurements = grouped.reduce((sum, [, rows]) => sum + rows.length, 0);
  return (
    <Panel
      title="Latency"
      span={6}
      aside={
        <Hint
          label="p50 and p99"
          text="Both are taken over the samples counted in the last column, not over a window of time. p99 is the boundary only one sample in a hundred is worse than, not the worst one seen. Each stage is measured on its own, in the order the stream flows through it. The two end-to-end rows run from the newest websocket frame in the snapshot the Watcher priced, to the entry being queued for the Executioner and to the box being established; they are measured, never summed from the stages."
          dwell={250}
        />
      }
    >
      <ScrollTable
        className="measurements"
        rows={measurements}
        visibleRows={measurements + grouped.length}
      >
        <thead>
          <tr>
            <th>measurement</th>
            <th>last</th>
            <th>p50</th>
            <th>p99</th>
            <th>samples</th>
          </tr>
        </thead>
        {grouped.map(([stage, rows]) => (
          <tbody key={stage}>
            <tr>
              <th scope="rowgroup" colSpan={5}>
                {stage}
              </th>
            </tr>
            {rows.map((row) => (
              <Row key={row.label} row={row} />
            ))}
          </tbody>
        ))}
      </ScrollTable>
    </Panel>
  );
});
