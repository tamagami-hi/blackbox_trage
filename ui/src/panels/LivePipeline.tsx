import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { Flowchart } from "../box_arbitrage/flowchart/Flowchart";
import { useEngine } from "../stores/engine";
import type { StageView, TokenView } from "../types/api";

const TOKEN_STAGES = new Set(["token_fetch", "token_cache"]);
const HEALTHY = new Set(["done", "running"]);

export function armed(stages: StageView[]): boolean {
  if (stages.length === 0) {
    return false;
  }
  return stages
    .filter((stage) => stage.id !== "trading_engine")
    .every((stage) => stage.status === "done");
}

function tokenNote(token: TokenView | null): string[] {
  if (token === null) {
    return [];
  }
  const notes: string[] = [];
  if (token.waiting_for_fetch !== null) {
    notes.push(`waiting for the token fetch: ${token.waiting_for_fetch}`);
  }
  if (token.failures > 0) {
    notes.push(`${token.failures} of ${token.attempts} token fetches failed`);
  }
  if (token.last_error !== null) {
    notes.push(`last token error: ${token.last_error}`);
  }
  return notes;
}

export function diagnosis(stages: StageView[], token: TokenView | null): string {
  const stuck = stages.find((stage) => stage.status !== "done" && stage.id !== "trading_engine");
  if (stuck === undefined) {
    const engine = stages.find((stage) => stage.id === "trading_engine");
    return `every start-up stage is done; the trading engine is ${engine?.status ?? "not reported"}`;
  }
  const parts = [
    `${HEALTHY.has(stuck.status) ? "now at" : "stopped at"} ${stuck.label}: ${stuck.status}`,
  ];
  if (stuck.detail !== "") {
    parts.push(stuck.detail);
  }
  if (stuck.attempts > 1) {
    parts.push(`${stuck.attempts} attempts`);
  }
  if (TOKEN_STAGES.has(stuck.id)) {
    parts.push(...tokenNote(token));
  }
  return parts.join(" · ");
}

export const LivePipeline = memo(function LivePipeline() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);
  const catalog = useEngine((store) => store.snapshot?.catalog ?? null);
  const token = useEngine((store) => store.snapshot?.token ?? null);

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
      <p
        className={armed(stages) ? "pipeline-where" : "pipeline-where pipeline-where--held"}
        aria-label="where the start-up stands"
      >
        {diagnosis(stages, token)}
      </p>
    </Panel>
  );
});
