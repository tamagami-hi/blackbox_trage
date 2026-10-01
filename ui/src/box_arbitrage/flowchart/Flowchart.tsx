import { formatClock, formatMillis } from "../../components/Value";
import type { CatalogView, HelperView, StageStatus, StageView } from "../../types/api";

const W = 1880;
const H = 520;

const COL = 372;
const NODE_W = 280;
const NODE_H = 76;
const ROW_A = 140;
const ROW_B = 380;

const col = (i: number): number => 8 + i * COL;

export type EdgeState = "untravelled" | "active" | "travelled";

export type NodeShape = "terminator" | "process" | "decision" | "store";

export function edgeState(from: StageView, to: StageView): EdgeState {
  if (from.status === "done" && to.status === "running") {
    return "active";
  }
  if (from.status === "done" && to.status === "done") {
    return "travelled";
  }
  return "untravelled";
}

export function shapeOf(id: string): NodeShape {
  if (id === "auto_login") return "terminator";
  if (id === "authenticate") return "decision";
  if (id === "spot_master_list") return "store";
  if (id === "option_subscribe") return "store";
  if (id === "trading_engine") return "terminator";
  return "process";
}

interface Slot {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  label: string;
}

const SLOTS: Slot[] = [
  { id: "auto_login", x: col(0), y: ROW_A, w: NODE_W, h: NODE_H, label: "auto login" },
  { id: "authenticate", x: col(1), y: ROW_A - 21, w: NODE_W, h: NODE_H + 42, label: "authenticate" },
  { id: "token_cache", x: col(2), y: ROW_A, w: NODE_W, h: NODE_H, label: "token cache" },
  { id: "instrument_download", x: col(3), y: ROW_A, w: NODE_W, h: NODE_H, label: "instrument download" },
  { id: "instrument_parse", x: col(4), y: ROW_A, w: NODE_W, h: NODE_H, label: "instrument parse" },
  { id: "spot_master_list", x: col(0), y: ROW_B, w: NODE_W, h: NODE_H, label: "spot master list" },
  { id: "spot_prices", x: col(1), y: ROW_B, w: NODE_W, h: NODE_H, label: "spot prices" },
  { id: "atm_band", x: col(2), y: ROW_B, w: NODE_W, h: NODE_H, label: "ATM band" },
  { id: "option_subscribe", x: col(3), y: ROW_B, w: NODE_W, h: NODE_H, label: "option subscribe" },
  { id: "trading_engine", x: col(4), y: ROW_B, w: NODE_W, h: NODE_H, label: "trading engine" },
];

const STEPS = ["A/C id fill", "TOTP fill", "A/C pin fill"];

function shapePath(slot: Slot, shape: NodeShape): string {
  const { x, y, w, h } = slot;
  if (shape === "decision") {
    return `M ${x + w / 2} ${y} L ${x + w} ${y + h / 2} L ${x + w / 2} ${y + h} L ${x} ${y + h / 2} Z`;
  }
  return "";
}

export function nodeMeta(stage: StageView): string {
  if (stage.status === "done" && stage.duration_ms !== null) {
    const at = stage.finished_at_ms === null ? "" : `${formatClock(stage.finished_at_ms)} · `;
    return `${at}${formatMillis(stage.duration_ms)}`;
  }
  if (stage.status === "failed") {
    return `failed · ${stage.attempts} attempt${stage.attempts === 1 ? "" : "s"}`;
  }
  if (stage.status === "running" && stage.started_at_ms !== null) {
    return `running since ${formatClock(stage.started_at_ms)}`;
  }
  return stage.status;
}

function Node({ slot, stage }: { slot: Slot; stage: StageView | undefined }) {
  const shape = shapeOf(slot.id);
  const status = stage?.status ?? "idle";
  const meta = stage === undefined ? status : nodeMeta(stage);

  const cx = slot.x + slot.w / 2;
  const cy = slot.y + slot.h / 2;

  return (
    <g data-status={status} data-stage={slot.id} data-shape={shape}>
      <title>
        {stage === undefined || stage.detail === ""
          ? slot.label
          : `${slot.label}: ${stage.detail}`}
      </title>

      {shape === "decision" ? (
        <>
          <path className="node-box" d={shapePath(slot, shape)} />
          <path className="sheen" d={shapePath(slot, shape)} />
        </>
      ) : shape === "terminator" || shape === "store" ? (
        <>
          <rect
            className="node-box"
            x={slot.x}
            y={slot.y}
            width={slot.w}
            height={slot.h}
            rx={shape === "terminator" ? slot.h / 2 : 0}
            ry={shape === "terminator" ? slot.h / 2 : 0}
          />
          <rect
            className="sheen"
            x={slot.x}
            y={slot.y}
            width={slot.w}
            height={slot.h}
            rx={shape === "terminator" ? slot.h / 2 : 0}
            ry={shape === "terminator" ? slot.h / 2 : 0}
          />
          {shape === "store" ? (
            <line
              className="store-rail"
              x1={slot.x}
              y1={slot.y + 14}
              x2={slot.x + slot.w}
              y2={slot.y + 14}
            />
          ) : null}
        </>
      ) : (
        <>
          <rect className="node-box" x={slot.x} y={slot.y} width={slot.w} height={slot.h} />
          <rect className="sheen" x={slot.x} y={slot.y} width={slot.w} height={slot.h} />
        </>
      )}

      <circle className="dot" cx={slot.x + 14} cy={slot.y + 16} r={4} />
      <text className="node-label" x={cx} y={cy + 2} textAnchor="middle">
        {slot.label}
      </text>
      <text className="node-meta" x={cx} y={cy + 20} textAnchor="middle">
        {meta}
      </text>
    </g>
  );
}

function LoginSteps({ stage }: { stage: StageView | undefined }) {
  const running = stage?.status === "running";
  const done = stage?.status === "done";
  return (
    <g className="steps">
      <text className="rail-label" x={col(0) + 10} y={18}>
        login sequence
      </text>
      {STEPS.map((label, index) => {
        const y = 26 + index * 32;
        const state = done ? "done" : running ? "running" : "idle";
        return (
          <g key={label} data-status={state} data-step={index + 1}>
            <rect className="step-box" x={col(0) + 10} y={y} width={220} height={26} />
            <text className="step-index" x={col(0) + 20} y={y + 17}>
              {index + 1}
            </text>
            <text className="step-label" x={col(0) + 40} y={y + 17}>
              {label}
            </text>
          </g>
        );
      })}
      <path
        className="edge step-link"
        data-state={done ? "travelled" : running ? "active" : "untravelled"}
        d={`M ${col(0) + 120} 130 L ${col(0) + 120} ${ROW_A}`}
      />
    </g>
  );
}

function Edge({
  from,
  to,
  state,
  label,
}: {
  from: [number, number];
  to: [number, number];
  state: EdgeState;
  label?: string;
}) {
  const [x1, y1] = from;
  const [x2, y2] = to;
  const mid = x1 + (x2 - x1) / 2;
  const path =
    y1 === y2
      ? `M ${x1} ${y1} L ${x2 - 7} ${y2}`
      : `M ${x1} ${y1} L ${mid} ${y1} L ${mid} ${y2} L ${x2 - 7} ${y2}`;
  return (
    <g className="edge-group">
      <path className="edge" data-state={state} d={path} />
      <path
        className="arrow"
        d={`M ${x2 - 7} ${y2 - 4} L ${x2} ${y2} L ${x2 - 7} ${y2 + 4} Z`}
        data-state={state}
      />
      {label === undefined ? null : (
        <text className="edge-label" x={mid} y={y1 === y2 ? y1 - 7 : (y1 + y2) / 2 - 7}>
          {label}
        </text>
      )}
    </g>
  );
}

const HELPER = { x: col(2), y: 26, w: NODE_W, h: NODE_H };

const HELPER_STATUS: Record<HelperView["state"], StageStatus> = {
  not_configured: "blocked",
  waiting: "idle",
  logging_in: "running",
  ready: "done",
  failed: "failed",
  refused: "failed",
};

const HELPER_WORD: Record<HelperView["state"], string> = {
  not_configured: "not configured",
  waiting: "waiting",
  logging_in: "logging in",
  ready: "ready · shares quotes",
  failed: "login failed",
  refused: "refused by Dhan",
};

export function helperStatus(helper: HelperView | null): StageStatus {
  return helper === null ? "idle" : HELPER_STATUS[helper.state];
}

function HelperNode({ helper, after }: { helper: HelperView | null; after: EdgeState }) {
  const status = helperStatus(helper);
  const { x, y, w, h } = HELPER;
  const fromX = col(1) + NODE_W / 2;
  return (
    <g data-status={status} data-stage="helper_account" data-shape="terminator">
      <path className="edge" data-state={after} d={`M ${fromX} ${ROW_A - 21} L ${fromX} ${y + h / 2} L ${x - 7} ${y + h / 2}`} />
      <path className="arrow" data-state={after} d={`M ${x - 7} ${y + h / 2 - 4} L ${x} ${y + h / 2} L ${x - 7} ${y + h / 2 + 4} Z`} />
      <text className="edge-label" x={fromX + 10} y={y + h / 2 - 7}>
        then
      </text>
      <title>{helper === null ? "helper account" : `helper account: ${helper.detail}`}</title>
      <rect className="node-box" x={x} y={y} width={w} height={h} rx={h / 2} ry={h / 2} />
      <rect className="sheen" x={x} y={y} width={w} height={h} rx={h / 2} ry={h / 2} />
      <circle className="dot" cx={x + 14} cy={y + 16} r={4} />
      <text className="node-label" x={x + w / 2} y={y + h / 2 + 2} textAnchor="middle">
        helper account
      </text>
      <text className="node-meta" x={x + w / 2} y={y + h / 2 + 20} textAnchor="middle">
        {helper === null ? "waiting for the engine" : HELPER_WORD[helper.state]}
      </text>
    </g>
  );
}

export function pollLabel(catalog: CatalogView | null): string {
  if (catalog === null) {
    return "REST · spots ride the quotes";
  }
  return `REST · ${catalog.spot_instruments} spots · ride the quotes`;
}

export function subscribeLabel(catalog: CatalogView | null): string {
  if (catalog === null || catalog.planned_total === 0) {
    return "one WS conn · awaiting the band";
  }
  return `one WS conn · ${catalog.planned_total} in ${catalog.planned_messages} messages`;
}

export const Flowchart = function Flowchart({
  stages,
  catalog,
  helper,
}: {
  stages: StageView[];
  catalog: CatalogView | null;
  helper: HelperView | null;
}) {
  if (stages.length === 0) {
    return null;
  }
  const at = (id: string) => stages.find((stage) => stage.id === id);
  const slot = (id: string) => SLOTS.find((entry) => entry.id === id) as Slot;

  const edgeFor = (a: string, b: string): EdgeState => {
    const from = at(a);
    const to = at(b);
    if (from === undefined || to === undefined) return "untravelled";
    return edgeState(from, to);
  };

  const right = (id: string): [number, number] => {
    const s = slot(id);
    return [s.x + s.w, s.y + s.h / 2];
  };
  const left = (id: string): [number, number] => {
    const s = slot(id);
    return [s.x, s.y + s.h / 2];
  };

  const auth = at("authenticate");
  const retrying = auth?.status === "failed";

  return (
    <svg className="flow" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="engine pipeline">
      <Edge from={right("auto_login")} to={left("authenticate")} state={edgeFor("auto_login", "authenticate")} />
      <Edge from={right("authenticate")} to={left("token_cache")} state={edgeFor("authenticate", "token_cache")} label="success" />
      <Edge from={right("token_cache")} to={left("instrument_download")} state={edgeFor("token_cache", "instrument_download")} />
      <Edge from={right("instrument_download")} to={left("instrument_parse")} state={edgeFor("instrument_download", "instrument_parse")} />
      <Edge from={right("spot_master_list")} to={left("spot_prices")} state={edgeFor("spot_master_list", "spot_prices")} />
      <Edge from={right("spot_prices")} to={left("atm_band")} state={edgeFor("spot_prices", "atm_band")} />
      <Edge from={right("atm_band")} to={left("option_subscribe")} state={edgeFor("atm_band", "option_subscribe")} />
      <Edge from={right("option_subscribe")} to={left("trading_engine")} state={edgeFor("option_subscribe", "trading_engine")} />

      <path
        className="edge"
        data-state={edgeFor("instrument_parse", "spot_master_list")}
        d={`M ${col(4) + NODE_W} ${ROW_A + NODE_H / 2} L ${W - 24} ${ROW_A + NODE_H / 2} L ${W - 24} 320 L ${col(0) + NODE_W / 2} 320 L ${col(0) + NODE_W / 2} ${ROW_B - 7}`}
      />
      <path
        className="arrow"
        data-state={edgeFor("instrument_parse", "spot_master_list")}
        d={`M ${col(0) + NODE_W / 2 - 4} ${ROW_B - 7} L ${col(0) + NODE_W / 2} ${ROW_B} L ${col(0) + NODE_W / 2 + 4} ${ROW_B - 7} Z`}
      />
      <text className="rail-label" x={W - 34} y={312} textAnchor="end">
        instrument CSV parsed
      </text>

      <text className="rail-label" x={col(1)} y={ROW_B - 14}>
        {pollLabel(catalog)}
      </text>
      <text className="rail-label" x={col(3)} y={ROW_B - 14}>
        {subscribeLabel(catalog)}
      </text>

      <path
        className="edge retry"
        data-state={retrying ? "active" : "untravelled"}
        d={`M ${col(1) + NODE_W / 2} ${ROW_A + NODE_H + 21} L ${col(1) + NODE_W / 2} 262 L ${col(0) + 60} 262 L ${col(0) + 60} ${ROW_A + NODE_H + 7}`}
      />
      <path
        className="arrow"
        data-state={retrying ? "active" : "untravelled"}
        d={`M ${col(0) + 56} ${ROW_A + NODE_H + 7} L ${col(0) + 60} ${ROW_A + NODE_H} L ${col(0) + 64} ${ROW_A + NODE_H + 7} Z`}
      />
      <text className="edge-label retry-label" x={col(0) + 240} y={254}>
        {retrying && auth !== undefined
          ? `5 retries on failure · ${auth.attempts} tried`
          : "5 retries on failure"}
      </text>

      <LoginSteps stage={at("auto_login")} />
      <HelperNode
        helper={helper}
        after={at("authenticate")?.status === "done" ? "travelled" : "untravelled"}
      />

      {SLOTS.map((entry) => (
        <Node key={entry.id} slot={entry} stage={at(entry.id)} />
      ))}
    </svg>
  );
};
