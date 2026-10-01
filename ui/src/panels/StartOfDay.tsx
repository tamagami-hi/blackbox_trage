import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { formatClock, formatMillis } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { StageView } from "../types/api";

export function stepTime(stage: StageView): string {
  if (stage.duration_ms !== null && stage.finished_at_ms !== null) {
    return `${formatClock(stage.finished_at_ms)} · ${formatMillis(stage.duration_ms)}`;
  }
  if (stage.started_at_ms !== null) {
    return `since ${formatClock(stage.started_at_ms)}`;
  }
  return stage.status;
}

export const StartOfDay = memo(function StartOfDay() {
  const stages = useEngine((store) => store.snapshot?.pipeline.stages ?? null);

  if (stages === null) {
    return (
      <Panel title="Start of day" span={6} tone="control">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const done = stages.filter((stage) => stage.status === "done").length;
  return (
    <Panel
      title="Start of day"
      span={6}
      tone="control"
      aside={
        <Pill tone={done === stages.length ? "good" : "neutral"}>
          {`${done} of ${stages.length} done`}
        </Pill>
      }
    >
      <ol className="start-of-day">
        {stages.map((stage) => (
          <li key={stage.id} data-status={stage.status} title={stage.detail}>
            <span className="dot" aria-hidden="true" />
            <span>
              {stage.label}
              {stage.attempts > 1 ? ` · ${stage.attempts} attempts` : ""}
            </span>
            <span>{stepTime(stage)}</span>
          </li>
        ))}
      </ol>
    </Panel>
  );
});
