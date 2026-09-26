import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { Flowchart } from "../box_arbitrage/flowchart/Flowchart";
import { useEngine } from "../stores/engine";
import { armed } from "../box_arbitrage/panels/TradingEngine";

export const LivePipeline = memo(function LivePipeline() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);
  const catalog = useEngine((store) => store.snapshot?.catalog ?? null);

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
      <Flowchart stages={stages} catalog={catalog} />
    </Panel>
  );
});
