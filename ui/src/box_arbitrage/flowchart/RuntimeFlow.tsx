import { memo, useEffect, useRef, useState } from "react";
import { Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { useEngine, useStale } from "../../stores/engine";
import type { RuntimeEdgeView, RuntimeNode, RuntimeNodeView } from "../../types/api";
import {
  LANES,
  NODE_H,
  NODE_W,
  RUNTIME_H,
  RUNTIME_W,
  SLOTS,
  advanced,
  counts,
  edgeKey,
  lineOf,
} from "./runtimeLayout";
import { MODE_TONE, STATE_WORD } from "./states";

const HOLD_MS = 1_200;

function useFlowing(edges: RuntimeEdgeView[], mode: string, live: boolean) {
  const previous = useRef<Map<string, number>>(new Map());
  const [until, setUntil] = useState<Record<string, number>>({});

  useEffect(() => {
    const moved = live ? advanced(previous.current, edges, mode) : [];
    previous.current = counts(edges);
    if (moved.length > 0) {
      const expires = Date.now() + HOLD_MS;
      setUntil((current) => ({
        ...current,
        ...Object.fromEntries(moved.map((key) => [key, expires])),
      }));
    }
  }, [edges, mode, live]);

  return (edge: RuntimeEdgeView): boolean =>
    live && (until[edgeKey(edge)] ?? 0) > Date.now();
}

function NodeBox({
  view,
  selected,
  onSelect,
}: {
  view: RuntimeNodeView;
  selected: boolean;
  onSelect: () => void;
}) {
  const { x, y } = SLOTS[view.node];
  const headline = view.facts[0];
  return (
    <g
      data-state={view.state}
      data-selected={selected}
      className="runtime-node"
      role="button"
      tabIndex={0}
      aria-label={`${view.label} · ${STATE_WORD[view.state]}`}
      aria-pressed={selected}
      onClick={onSelect}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onSelect();
        }
      }}
    >
      <title>{`${view.label}: ${STATE_WORD[view.state]}. ${view.reason}`}</title>
      <rect className="node-box" x={x} y={y} width={NODE_W} height={NODE_H} />
      <text className="node-label" x={x + 10} y={y + 20}>
        {view.label}
      </text>
      {headline === undefined ? null : (
        <text className="node-fact" x={x + 10} y={y + 38}>
          {`${headline[0]} ${headline[1]}`}
        </text>
      )}
      <circle className="dot" cx={x + 14} cy={y + 52} r={4} />
      <text className="node-meta" x={x + 24} y={y + 55}>
        {STATE_WORD[view.state]}
      </text>
    </g>
  );
}

function Edge({ edge, flowing }: { edge: RuntimeEdgeView; flowing: boolean }) {
  const line = lineOf(edge);
  if (line === undefined) {
    return null;
  }
  const state = edge.count === null ? "untracked" : flowing ? "flowing" : "idle";
  return (
    <g className="runtime-edge" data-state={state}>
      <line
        x1={line.x1}
        y1={line.y1}
        x2={line.x2}
        y2={line.y2}
        markerEnd={`url(#runtime-arrow-${state})`}
      />
      <text x={line.lx} y={line.ly} textAnchor={line.anchor}>
        {edge.carries}
      </text>
    </g>
  );
}

export const RuntimeFlow = memo(function RuntimeFlow({
  selected = null,
  onSelect = () => undefined,
  span = 6,
}: {
  selected?: RuntimeNode | null;
  onSelect?: (node: RuntimeNode | null) => void;
  span?: number;
}) {
  const runtime = useEngine((store) => store.snapshot?.runtime ?? null);
  const interval = useEngine((store) => store.publishIntervalMs);
  const live = !useStale();
  const edges = runtime?.edges ?? [];
  const isFlowing = useFlowing(edges, runtime?.mode ?? "", live);

  if (runtime === null || runtime.nodes.length === 0) {
    return (
      <Panel title="Engine flow" span={span} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const mode = runtime.mode === "" ? "idle" : runtime.mode;

  return (
    <Panel
      title="Engine flow"
      span={span}
      tone="telemetry"
      aside={
        <>
          <Pill tone={MODE_TONE[mode] ?? "off"}>{mode}</Pill>
          <Pill tone={live ? "neutral" : "warn"}>
            {live ? `streaming · ${interval ?? 250} ms` : "frozen"}
          </Pill>
        </>
      }
    >
      {live ? null : (
        <p className="muted">
          The stream is lost, so this is the last frame the engine sent and none of it is
          known to be current.
        </p>
      )}
      <div className="runtime-scroll" data-frozen={!live}>
        <svg
          className="flow runtime-flow"
          viewBox={`0 0 ${RUNTIME_W} ${RUNTIME_H}`}
          role="group"
          aria-label="The engine's runtime flow; the node report below carries the same states as text"
        >
          <defs>
            {["idle", "flowing", "untracked"].map((state) => (
              <marker
                key={state}
                id={`runtime-arrow-${state}`}
                viewBox="0 0 8 8"
                refX="7"
                refY="4"
                markerWidth="7"
                markerHeight="7"
                orient="auto"
              >
                <path className={`runtime-arrow ${state}`} d="M 0 0 L 8 4 L 0 8 z" />
              </marker>
            ))}
          </defs>
          {LANES.map((lane) => (
            <text key={lane.label} className="runtime-lane" x={20} y={lane.y}>
              {lane.label}
            </text>
          ))}
          {edges.map((edge) => (
            <Edge key={edgeKey(edge)} edge={edge} flowing={isFlowing(edge)} />
          ))}
          {runtime.nodes.map((view) => (
            <NodeBox
              key={view.node}
              view={view}
              selected={selected === view.node}
              onSelect={() => onSelect(selected === view.node ? null : view.node)}
            />
          ))}
        </svg>
      </div>
    </Panel>
  );
});
