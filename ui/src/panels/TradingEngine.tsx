import { memo } from "react";
import { Facts, Group, Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import type { Tone } from "../components/Pill";
import { rupeesOf } from "../components/Field";
import { formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";
import { BudgetLedger } from "./BudgetLedger";
import type { ExecutionView, MissedView, StageView, WatcherView } from "../types/api";
import type { SavedProfile } from "../types/profile";

type Row = [string, string];

const BAND: Record<string, string> = { one: "±1 strike", two: "±2 strikes", three: "±3 strikes" };

const DUPLICATION: Record<string, string> = {
  highest_expected_net: "one per underlying, max profit",
  multiple_per_underlying: "several per underlying",
};

const MODE_TONE: Record<string, Tone> = { paper: "good", live: "live", idle: "off" };

export function armed(stages: StageView[]): boolean {
  if (stages.length === 0) {
    return false;
  }
  return stages
    .filter((stage) => stage.id !== "trading_engine")
    .every((stage) => stage.status === "done");
}

export function configuration(profile: SavedProfile | null): Row[] {
  if (profile === null) {
    return [["profile", "none applied"]];
  }
  const { watcher, selector, margin, exits, execution } = profile;
  return [
    [
      "lots per box",
      execution === undefined ? "—" : `${execution.lot_multiplier} × each underlying's lot size`,
    ],
    ["entry gate", watcher === undefined ? "—" : rupeesOf(watcher.entry_gate_paise)],
    ["safety buffer", watcher === undefined ? "—" : rupeesOf(watcher.safety_buffer_paise)],
    ["box around ATM", selector === undefined ? "—" : (BAND[selector.band] ?? selector.band)],
    [
      "margin budget",
      margin === undefined
        ? "—"
        : `${rupeesOf(margin.entered_budget_paise)} · ${margin.authoritative_source.replace("_", " ")}`,
    ],
    [
      "boxes per underlying",
      watcher === undefined ? "—" : (DUPLICATION[watcher.duplication] ?? watcher.duplication),
    ],
    ["profit target", exits === undefined ? "—" : `${exits.profit_capture_percent}% of expected net`],
    [
      "priced on",
      watcher === undefined ? "—" : watcher.quantity_aware ? "five-level depth" : "best quote",
    ],
  ];
}

export function successRate(execution: ExecutionView): string {
  if (execution.entries_accepted === 0) {
    return "no entry yet";
  }
  const rate = (execution.entries_established / execution.entries_accepted) * 100;
  return `${rate.toFixed(1)}%`;
}

export function telemetry(
  watcher: WatcherView,
  execution: ExecutionView,
  missed: MissedView,
  mode: string,
): Row[] {
  const depth = watcher.authorising_arm === "depth_aware";
  const evaluated = depth ? watcher.depth_evaluated : watcher.touch_evaluated;
  const qualified = depth ? watcher.depth_qualified : watcher.touch_qualified;
  return [
    ["watching", `${formatInteger(evaluated)} boxes, ${formatInteger(qualified)} qualified`],
    ["open", formatInteger(execution.open_boxes)],
    ["closed", formatInteger(execution.exits_settled + execution.unwinds_flattened)],
    ["attempted", formatInteger(execution.entries_accepted)],
    ["aborted", formatInteger(execution.entries_aborted)],
    ["missed after fill", formatInteger(execution.entries_missed)],
    ["partial", formatInteger(execution.unresolved_boxes + execution.awaiting_unwind)],
    ["missed", formatInteger(missed.distinct)],
    ["success rate", successRate(execution)],
    ["box vs broker", mode === "live" ? "per fill" : "n/a in paper"],
  ];
}

export function gainVsMargin(execution: ExecutionView, budget: string): string {
  const base = Number(budget);
  if (!Number.isFinite(base) || base <= 0) {
    return "no budget set";
  }
  const net = Number(execution.realised_gains) - Number(execution.realised_losses);
  return `${((net / base) * 100).toFixed(2)}%`;
}

export const TradingEngine = memo(function TradingEngine() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);
  const profile = useEngine((store) => store.snapshot?.profiles_view.active_profile ?? null);
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);
  const execution = useEngine((store) => store.snapshot?.execution ?? null);
  const missed = useEngine((store) => store.snapshot?.missed ?? null);
  const mode = useEngine((store) => store.snapshot?.runtime.mode ?? "idle");

  if (stages === null || watcher === null || execution === null || missed === null) {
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
          <Pill tone={MODE_TONE[mode] ?? "off"}>{mode === "" ? "idle" : mode}</Pill>
          <Pill tone={ready ? "good" : "off"}>{ready ? "armed" : "inert"}</Pill>
        </>
      }
    >
      {ready ? null : <p className="engine-note">{note}</p>}
      <div className="trio">
        <section>
          <Group label="Configurations">
            <Facts tight rows={configuration(profile)} />
          </Group>
        </section>
        <section>
          <Group label="Trade telemetry">
            <Facts tight rows={telemetry(watcher, execution, missed, mode)} />
          </Group>
        </section>
        <section>
          <Group label="P&L statement">
            {[
              ["overall profit", execution.realised_gains],
              ["overall loss", execution.realised_losses],
              ["gain vs margin", gainVsMargin(execution, watcher.base_budget)],
            ].map(([label, value]) => (
              <dl className="money" key={label}>
                <dt>{label}</dt>
                <dd className="lead">{value}</dd>
              </dl>
            ))}
          </Group>
          <Group label="Authoritative margin, now">
            <BudgetLedger />
          </Group>
        </section>
      </div>
    </Panel>
  );
});
