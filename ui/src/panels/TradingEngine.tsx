import { memo } from "react";
import type { ReactNode } from "react";
import { Facts, Group, Panel } from "../components/Panel";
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

const CONFIGURATION: string[] = [
  "entry gate",
  "safety buffer",
  "box around ATM",
  "authoritative margin",
  "trades per day",
  "profit target",
];

const TELEMETRY: string[] = [
  "watching",
  "open",
  "closed",
  "attempted",
  "aborted",
  "partial",
  "missed",
  "success rate",
  "box vs broker",
];

const LEDGER: string[] = ["overall profit", "overall loss", "gain vs margin"];

const notBuilt = (label: string): [string, ReactNode] => [
  label,
  <Value metric={NOT_BUILT} />,
];

export const TradingEngine = memo(function TradingEngine() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);

  if (stages === null) {
    return (
      <Panel title="Arbitrage engine" span={12} tone="ledger">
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
      title="Arbitrage engine · trading engine"
      span={12}
      tone="ledger"
      aside={
        <>
          <Pill tone="off">paper</Pill>
          <Pill tone={ready ? "good" : "off"}>{ready ? "armed" : "inert"}</Pill>
        </>
      }
    >
      {ready ? null : <p className="engine-note">{note}</p>}
      <div className="trio">
        <section>
          <Group label="Configurations">
            <Facts tight rows={CONFIGURATION.map(notBuilt)} />
          </Group>
        </section>
        <section>
          <Group label="Trade telemetry">
            <Facts tight rows={TELEMETRY.map(notBuilt)} />
          </Group>
        </section>
        <section>
          <Group label="P&L statement">
            {LEDGER.map((label) => (
              <dl className="money" key={label}>
                <dt>{label}</dt>
                <dd className="lead">
                  <Value metric={NOT_BUILT} />
                </dd>
              </dl>
            ))}
          </Group>
        </section>
      </div>
    </Panel>
  );
});
