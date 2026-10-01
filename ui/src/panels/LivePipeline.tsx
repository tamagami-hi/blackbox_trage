import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { Flowchart } from "../box_arbitrage/flowchart/Flowchart";
import { useEngine } from "../stores/engine";
import type { LoginView, StageView } from "../types/api";

const LOGIN_STAGES = new Set(["auto_login", "authenticate", "token_cache"]);
const HEALTHY = new Set(["done", "running"]);

export function armed(stages: StageView[]): boolean {
  if (stages.length === 0) {
    return false;
  }
  return stages
    .filter((stage) => stage.id !== "trading_engine")
    .every((stage) => stage.status === "done");
}

function loginNote(login: LoginView | null): string[] {
  if (login === null) {
    return [];
  }
  const notes: string[] = [];
  if (login.waiting_for_window !== null) {
    notes.push(`waiting for the login window: ${login.waiting_for_window}`);
  }
  if (login.failures > 0) {
    notes.push(`${login.failures} of ${login.attempts} login attempts failed`);
  }
  if (login.last_error !== null) {
    notes.push(`last login error: ${login.last_error}`);
  }
  return notes;
}

export function diagnosis(stages: StageView[], login: LoginView | null): string {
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
  if (LOGIN_STAGES.has(stuck.id)) {
    parts.push(...loginNote(login));
  }
  return parts.join(" · ");
}

export const LivePipeline = memo(function LivePipeline() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);
  const catalog = useEngine((store) => store.snapshot?.catalog ?? null);
  const login = useEngine((store) => store.snapshot?.login ?? null);
  const helper = useEngine((store) => store.snapshot?.helper ?? null);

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
      <Flowchart stages={stages} catalog={catalog} helper={helper} />
      {helper === null || helper.state === "not_configured" ? null : (
        <p className="pipeline-where" aria-label="helper account">
          {`helper account: ${helper.detail}`}
        </p>
      )}
      <p
        className={armed(stages) ? "pipeline-where" : "pipeline-where pipeline-where--held"}
        aria-label="where the start-up stands"
      >
        {diagnosis(stages, login)}
      </p>
    </Panel>
  );
});
