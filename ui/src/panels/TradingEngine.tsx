import { memo } from "react";
import type { ReactNode } from "react";
import { Facts, Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { Value } from "../components/Value";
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

const READINGS: string[] = [
  "entry gate",
  "safety buffer",
  "box around ATM",
  "margin",
  "watching",
  "open",
  "closed",
  "attempted",
  "success rate",
  "overall profit",
  "overall loss",
  "gain vs margin",
  "box vs broker",
];

export const TradingEngine = memo(function TradingEngine() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);

  if (stages === null) {
    return (
      <Panel title="Trading engine" span={4}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const ready = armed(stages);
  const trading = stages.find((stage) => stage.id === "trading_engine");
  const note =
    trading === undefined || trading.detail === ""
      ? "waiting for every upstream stage to complete"
      : trading.detail;

  return (
    <Panel
      title="Trading engine"
      span={4}
      aside={<Pill tone={ready ? "good" : "off"}>{ready ? "armed" : "inert"}</Pill>}
    >
      {ready ? null : <p className="engine-note">{note}</p>}
      <Facts
        rows={[
          ["mode", <Pill tone="off">paper</Pill>],
          ...READINGS.map(
            (label): [string, ReactNode] => [label, <Value metric={NOT_BUILT} />],
          ),
        ]}
      />
    </Panel>
  );
});
