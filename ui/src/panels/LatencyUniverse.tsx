import { memo } from "react";
import { Hint } from "../components/Hint";
import { Panel } from "../components/Panel";
import { Value, formatInteger, formatMicros } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { Measurement, Metric } from "../types/api";

function measured(millis: number | null): Metric<number> {
  return {
    value: millis === null ? null : millis * 1_000,
    capability: "built",
  };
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
      <Panel title="Latency universe" span={3}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const frontend: Measurement = {
    label: "frontend update",
    last: measured(frontendLast),
    p50: measured(frontendP50),
    p95: { value: null, capability: "not_built" },
    p99: measured(frontendP99),
    max: { value: null, capability: "not_built" },
    samples: frontendSamples,
  };

  const overall: Measurement = {
    label: "overall total",
    last: { value: null, capability: "not_built" },
    p50: { value: null, capability: "not_built" },
    p95: { value: null, capability: "not_built" },
    p99: { value: null, capability: "not_built" },
    max: { value: null, capability: "not_built" },
    samples: 0,
  };

  const rows = [
    latency.sweep_interval,
    latency.frame_interval,
    latency.universe_scan,
    latency.order_dispatch,
    latency.order_acknowledged,
    latency.order_first_fill,
    latency.order_final_fill,
    frontend,
    latency.backend,
    overall,
  ];

  return (
    <Panel
      title="Latency universe"
      span={3}
      aside={
        <Hint
          label="p50 and p99"
          text="Both are taken over the samples counted in the last column, not over a window of time. p99 is the boundary only one sample in a hundred is worse than, not the worst one seen."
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
        <tbody>
          {rows.map((row) => (
            <Row key={row.label} row={row} />
          ))}
        </tbody>
      </table>
    </Panel>
  );
});
