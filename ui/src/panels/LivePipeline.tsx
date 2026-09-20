import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { Value } from "../components/Value";
import { Flowchart } from "../flowchart/Flowchart";
import { useEngine } from "../stores/engine";
import type { StageView } from "../types/api";

const NOT_BUILT = { value: null, capability: "not_built" } as const;

export function armed(stages: StageView[]): boolean {
  if (stages.length === 0) {
    return false;
  }
  return stages
    .filter((stage) => stage.id !== "trading_engine")
    .every((stage) => stage.status === "done");
}

function TradingEngine({ stages }: { stages: StageView[] }) {
  const ready = armed(stages);
  const trading = stages.find((stage) => stage.id === "trading_engine");

  return (
    <div className="trading-engine" data-armed={ready}>
      <h3>Arbitrage engine · trading engine</h3>
      {ready ? null : (
        <p className="muted" style={{ marginBottom: "0.5rem" }}>
          {trading?.detail === "" || trading === undefined
            ? "waiting for every upstream stage to complete"
            : trading.detail}
        </p>
      )}
      <div className="three">
        <dl className="facts">
          <dt>mode</dt>
          <dd>
            <Pill tone="off">paper</Pill>
          </dd>
          <dt>entry gate</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>safety buffer</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>box around ATM</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>margin</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
        </dl>
        <dl className="facts">
          <dt>watching</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>open</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>closed</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>attempted</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>success rate</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
        </dl>
        <dl className="facts">
          <dt>overall profit</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>overall loss</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>gain vs margin</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
          <dt>box vs broker</dt>
          <dd>
            <Value metric={NOT_BUILT} />
          </dd>
        </dl>
      </div>
    </div>
  );
}

export const LivePipeline = memo(function LivePipeline() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);

  if (stages === null) {
    return (
      <Panel title="Live pipeline" span={12}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const done = stages.filter((stage) => stage.status === "done").length;

  return (
    <Panel
      title="Live pipeline"
      span={12}
      aside={
        <Pill tone={armed(stages) ? "good" : "neutral"}>
          {`${done} of ${stages.length} done`}
        </Pill>
      }
    >
      <div className="pipeline-body">
        <Flowchart stages={stages} />
        <TradingEngine stages={stages} />
      </div>
    </Panel>
  );
});
