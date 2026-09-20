import { memo } from "react";
import type { StageView } from "../types/api";

const BOX_WIDTH = 200;
const BOX_HEIGHT = 52;
const COLUMN = 240;
const ROW = 88;

interface Placed {
  stage: StageView;
  x: number;
  y: number;
}

export type EdgeState = "untravelled" | "active" | "travelled";

export function edgeState(from: StageView, to: StageView): EdgeState {
  if (from.status === "done" && to.status === "running") {
    return "active";
  }
  if (from.status === "done" && to.status === "done") {
    return "travelled";
  }
  return "untravelled";
}

function place(stages: StageView[]): Placed[] {
  return stages.map((stage, index) => ({
    stage,
    x: (index % 5) * COLUMN,
    y: Math.floor(index / 5) * ROW,
  }));
}

function Node({ placed }: { placed: Placed }) {
  const { stage, x, y } = placed;
  const meta =
    stage.status === "done" && stage.duration_ms !== null
      ? `${stage.duration_ms} ms`
      : stage.status === "failed"
        ? `${stage.attempts} attempt${stage.attempts === 1 ? "" : "s"}`
        : stage.status;

  return (
    <g data-status={stage.status} data-stage={stage.id}>
      <title>{stage.detail === "" ? stage.label : `${stage.label}: ${stage.detail}`}</title>
      <rect className="node-box" x={x} y={y} width={BOX_WIDTH} height={BOX_HEIGHT} rx={3} />
      <rect className="sheen" x={x} y={y} width={BOX_WIDTH} height={BOX_HEIGHT} rx={3} />
      <circle className="dot" cx={x + 14} cy={y + 19} r={4} />
      <text className="node-label" x={x + 28} y={y + 23}>
        {stage.label}
      </text>
      <text className="node-meta" x={x + 28} y={y + 40}>
        {meta}
      </text>
    </g>
  );
}

function Edge({ from, to }: { from: Placed; to: Placed }) {
  const state = edgeState(from.stage, to.stage);
  const sameRow = from.y === to.y;
  const startX = sameRow ? from.x + BOX_WIDTH : from.x + BOX_WIDTH / 2;
  const startY = sameRow ? from.y + BOX_HEIGHT / 2 : from.y + BOX_HEIGHT;
  const endX = sameRow ? to.x - 6 : to.x + BOX_WIDTH / 2;
  const endY = sameRow ? to.y + BOX_HEIGHT / 2 : to.y - 6;

  const path = sameRow
    ? `M ${startX} ${startY} L ${endX} ${endY}`
    : `M ${startX} ${startY} V ${startY + 11} H ${endX} V ${endY}`;

  const arrow = sameRow
    ? `${endX},${endY} ${endX - 5},${endY - 3} ${endX - 5},${endY + 3}`
    : `${endX},${endY} ${endX - 3},${endY - 5} ${endX + 3},${endY - 5}`;

  return (
    <>
      <path className="edge" data-state={state} d={path} />
      <polygon className="arrow" points={arrow} />
    </>
  );
}

export const Flowchart = memo(function Flowchart({ stages }: { stages: StageView[] }) {
  if (stages.length === 0) {
    return <p className="muted">no pipeline reported yet</p>;
  }
  const placed = place(stages);
  const rows = Math.ceil(stages.length / 5);
  const width = Math.min(stages.length, 5) * COLUMN;
  const height = rows * ROW;

  return (
    <svg
      className="flow"
      viewBox={`-2 -2 ${width + 4} ${height + 4}`}
      role="img"
      aria-label="engine pipeline"
    >
      {placed.slice(0, -1).map((from, index) => {
        const to = placed[index + 1];
        return to === undefined ? null : (
          <Edge key={`${from.stage.id}-edge`} from={from} to={to} />
        );
      })}
      {placed.map((entry) => (
        <Node key={entry.stage.id} placed={entry} />
      ))}
    </svg>
  );
});
