import { memo } from "react";
import { Hint } from "../components/Hint";
import { Panel } from "../components/Panel";
import { Value, formatInteger, formatMicros } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { LatencyView, Measurement, Metric } from "../types/api";

const NOT_BUILT: Metric<number> = { value: null, capability: "not_built" };

function measured(millis: number | null): Metric<number> {
  return {
    value: millis === null ? null : millis * 1_000,
    capability: "built",
  };
}

function stages(latency: LatencyView, frontend: Measurement): [string, Measurement[]][] {
  const overall: Measurement = {
    label: "overall total",
    note: "not built; independent stages are never summed, because their p99s do not add",
    last: NOT_BUILT,
    p50: NOT_BUILT,
    p95: NOT_BUILT,
    p99: NOT_BUILT,
    max: NOT_BUILT,
    samples: 0,
  };
  return [
    ["Feed", [latency.sweep_interval, latency.frame_interval]],
    ["Selector", [latency.selector_pass]],
    ["Margin Sense", [latency.margin_sweep, latency.margin_call]],
    ["Watcher", [latency.universe_scan]],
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
    ["End to end", [overall]],
  ];
}

function Row({ row }: { row: Measurement }) {
  if (row.last.capability === "not_built") {
    return (
      <tr>
        <td>{row.label}</td>
        <td className="unbuilt" colSpan={4}>
          {row.note ?? "not built"}
        </td>
      </tr>
    );
  }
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
      <Panel title="Latency universe" span={3}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const frontend: Measurement = {
    label: "frontend update",
    note: null,
    last: measured(frontendLast),
    p50: measured(frontendP50),
    p95: NOT_BUILT,
    p99: measured(frontendP99),
    max: NOT_BUILT,
    samples: frontendSamples,
  };

  return (
    <Panel
      title="Latency universe"
      span={3}
      aside={
        <Hint
          label="p50 and p99"
          text="Both are taken over the samples counted in the last column, not over a window of time. p99 is the boundary only one sample in a hundred is worse than, not the worst one seen. Each stage is measured on its own, in the order the stream flows through it."
          dwell={250}
        />
      }
    >
      <table className="measurements">
        <thead>
          <tr>
            <th>measurement</th>
            <th>last</th>
            <th>p50</th>
            <th>p99</th>
            <th>samples</th>
          </tr>
        </thead>
        {stages(latency, frontend).map(([stage, rows]) => (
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
      </table>
    </Panel>
  );
});
