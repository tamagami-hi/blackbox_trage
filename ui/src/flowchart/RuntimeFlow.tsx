import { memo, useEffect, useRef, useState } from "react";
import { Facts, Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import type { Tone } from "../components/Pill";
import { useEngine, useStale } from "../stores/engine";
import type { NodeState, RuntimeEdgeView, RuntimeNode, RuntimeNodeView } from "../types/api";
import {
  NODE_H,
  NODE_W,
  RUNTIME_H,
  RUNTIME_W,
  SLOTS,
  advanced,
  counts,
  edgeKey,
  labelAt,
  lineOf,
} from "./runtimeLayout";

const HOLD_MS = 1_200;

const MODE_TONE: Record<string, Tone> = { paper: "good", live: "live", idle: "off" };

const STATE_WORD: Record<NodeState, string> = {
  waiting: "waiting",
  ready: "ready",
  active: "active",
  blocked: "blocked",
  degraded: "degraded",
  recovering: "recovering",
  halted: "halted",
  not_built: "not built",
};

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

function NodeBox({ view, onSelect }: { view: RuntimeNodeView; onSelect: () => void }) {
  const { x, y } = SLOTS[view.node];
  const headline = view.facts[0];
  return (
    <g data-state={view.state} className="runtime-node" onClick={onSelect}>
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
  const label = labelAt(line);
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
      <text x={label.x} y={label.y} textAnchor={line.anchor}>
        {edge.carries}
      </text>
    </g>
  );
}

function Detail({ view }: { view: RuntimeNodeView | undefined }) {
  if (view === undefined) {
    return <p className="muted">Select a node for what the engine reports about it.</p>;
  }
  return (
    <div className="runtime-detail" aria-live="polite">
      <p>
        <strong>{view.label}</strong> · {STATE_WORD[view.state]}
        {view.reason === "" ? "" : ` — ${view.reason}`}
      </p>
      {view.facts.length === 0 ? null : <Facts tight rows={view.facts} />}
    </div>
  );
}

export const RuntimeFlow = memo(function RuntimeFlow() {
  const runtime = useEngine((store) => store.snapshot?.runtime ?? null);
  const live = !useStale();
  const [selected, setSelected] = useState<RuntimeNode | null>(null);
  const edges = runtime?.edges ?? [];
  const isFlowing = useFlowing(edges, runtime?.mode ?? "", live);

  if (runtime === null || runtime.nodes.length === 0) {
    return (
      <Panel title="Engine flow" span={6} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Engine flow"
      span={6}
      tone="telemetry"
      aside={
        <>
          <Pill tone={MODE_TONE[runtime.mode] ?? "off"}>
            {runtime.mode === "" ? "idle" : runtime.mode}
          </Pill>
          <Pill tone={live ? "neutral" : "warn"}>{live ? "streaming" : "frozen"}</Pill>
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
          role="img"
          aria-label="The engine's runtime flow; the list below carries the same states as text"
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
          {edges.map((edge) => (
            <Edge key={edgeKey(edge)} edge={edge} flowing={isFlowing(edge)} />
          ))}
          {runtime.nodes.map((view) => (
            <NodeBox key={view.node} view={view} onSelect={() => setSelected(view.node)} />
          ))}
        </svg>
      </div>
      <ul className="runtime-list">
        {runtime.nodes.map((view) => (
          <li key={view.node} data-state={view.state}>
            <button
              type="button"
              aria-pressed={selected === view.node}
              onClick={() => setSelected(selected === view.node ? null : view.node)}
            >
              <span className="dot" aria-hidden="true" />
              {view.label} · {STATE_WORD[view.state]}
            </button>
          </li>
        ))}
      </ul>
      <Detail view={runtime.nodes.find((view) => view.node === selected)} />
    </Panel>
  );
});
