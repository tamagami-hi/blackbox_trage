import { memo } from "react";
import { Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { STATE_TONE, STATE_WORD } from "../flowchart/states";
import { useEngine } from "../../stores/engine";
import type { NodeState, RuntimeNode, RuntimeNodeView } from "../../types/api";

const SUMMARY: NodeState[] = ["active", "ready", "waiting", "blocked", "degraded", "halted"];

export function tally(nodes: RuntimeNodeView[]): [NodeState, number][] {
  return SUMMARY.map((state) => [state, nodes.filter((node) => node.state === state).length]);
}

function Card({
  view,
  selected,
  onSelect,
}: {
  view: RuntimeNodeView;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <article className="node-card" data-state={view.state} data-selected={selected}>
      <button type="button" className="node-card-head" aria-pressed={selected} onClick={onSelect}>
        <span className="dot" aria-hidden="true" />
        <span className="node-card-name">{view.label}</span>
        <Pill tone={STATE_TONE[view.state]}>{STATE_WORD[view.state]}</Pill>
      </button>
      {view.reason === "" ? null : <p className="node-card-reason">{view.reason}</p>}
      {view.facts.length === 0 ? null : (
        <dl className="node-card-facts">
          {view.facts.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      )}
    </article>
  );
}

export const NodeReport = memo(function NodeReport({
  selected,
  onSelect,
  span = 6,
}: {
  selected: RuntimeNode | null;
  onSelect: (node: RuntimeNode | null) => void;
  span?: number;
}) {
  const nodes = useEngine((store) => store.snapshot?.runtime.nodes ?? null);

  if (nodes === null || nodes.length === 0) {
    return (
      <Panel title="Engine report" span={span} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  return (
    <Panel title="Engine report" span={span} tone="telemetry">
      <div className="node-summary" role="list" aria-label="nodes by state">
        {tally(nodes).map(([state, count]) => (
          <div key={state} role="listitem" data-state={state} data-empty={count === 0}>
            <span className="node-summary-count">{count}</span>
            <span className="node-summary-label">{STATE_WORD[state]}</span>
          </div>
        ))}
      </div>
      <div className="node-cards">
        {nodes.map((view) => (
          <Card
            key={view.node}
            view={view}
            selected={selected === view.node}
            onSelect={() => onSelect(selected === view.node ? null : view.node)}
          />
        ))}
      </div>
    </Panel>
  );
});
