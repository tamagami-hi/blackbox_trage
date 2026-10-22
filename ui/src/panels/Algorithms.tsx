import { memo, useState } from "react";
import { api } from "../api/client";
import { Hint } from "../components/Hint";
import { ModePair } from "../components/ModePair";
import { Panel } from "../components/Panel";
import { useEngine, useSpectator } from "../stores/engine";
import type { AlgorithmMode, AlgorithmView } from "../types/api";

const ON_HELP =
  "Whether the algorithm is used at all: while it is off nothing is prepared for it, no universe, no feed, no pages. It moves only outside 08:45 to 15:45 IST on a trading day, and not while it holds a box. Switching it off returns its mode to paper.";

const MODE_HELP =
  "Paper or live, exactly one. Live places real orders only while Live Trading is on and the kill switch is off; with Live Trading off a live choice is armed and still trades on paper. The mode moves at any hour, and a box stays on the venue it opened on.";

export function holdsLine(view: AlgorithmView): string {
  const { paper, live } = view.holds;
  if (paper + live === 0) {
    return "flat";
  }
  return `${paper} paper · ${live} live`;
}

export function pnlLine(view: AlgorithmView): string {
  const { paper, live } = view.holds;
  if (paper + live === 0) {
    return "flat";
  }
  const shown = (held: number, value: string | null) =>
    held === 0 ? "flat" : (value ?? "not priced");
  return `paper ${shown(paper, view.pnl.paper)} · live ${shown(live, view.pnl.live)}`;
}

function Card({ view }: { view: AlgorithmView }) {
  const spectator = useSpectator();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const act = async (send: () => Promise<unknown>) => {
    setBusy(true);
    setProblem(null);
    try {
      await send();
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const onBlocked = view.on_refusal !== null;
  const toggleOn = () => void act(() => api.setAlgorithmOn(view.key, !view.on));
  const choose = (mode: AlgorithmMode) => void act(() => api.setAlgorithmMode(view.key, mode));
  const reasons = [view.on_refusal, view.on ? view.mode_refusal : null].filter(
    (reason): reason is string => reason !== null,
  );

  return (
    <article className="algorithm" data-effective={view.effective} aria-label={view.label}>
      <header className="algorithm-head">
        <span className="algorithm-name">{view.label}</span>
        <span className="algorithm-state" data-effective={view.effective}>
          {view.state}
        </span>
      </header>
      <div className="switch">
        <span className="switch-name">
          <span>algorithm</span>
        </span>
        <Hint
          label={`${view.label} on`}
          text={onBlocked ? `${ON_HELP} Cannot move now: ${view.on_refusal}.` : ON_HELP}
        />
        <button
          type="button"
          className="toggle"
          data-on={view.on}
          disabled={busy || spectator || onBlocked}
          title={view.on_refusal ?? undefined}
          aria-label={`${view.label} ${view.on ? "on" : "off"}`}
          onClick={toggleOn}
        >
          {view.on ? "on" : "off"}
        </button>
      </div>
      <div className="switch">
        <span className="switch-name">
          <span>mode</span>
        </span>
        <Hint
          label={`${view.label} mode`}
          text={
            view.mode_refusal === null
              ? MODE_HELP
              : `${MODE_HELP} Cannot move now: ${view.mode_refusal}.`
          }
        />
        <ModePair
          label={view.label}
          selected={view.on ? view.mode : null}
          disabled={busy || spectator || !view.on}
          reason={view.mode_refusal}
          onSelect={choose}
        />
      </div>
      {reasons.length === 0 ? null : (
        <p className="muted algorithm-reason">{reasons.join("; ")}</p>
      )}
      <dl className="facts tight">
        <dt>holds</dt>
        <dd>{holdsLine(view)}</dd>
        <dt>P&amp;L now</dt>
        <dd>{pnlLine(view)}</dd>
        {view.pages.length === 0 ? null : (
          <>
            <dt>pages</dt>
            <dd>controls · telemetry</dd>
          </>
        )}
      </dl>
      {problem === null ? null : <p className="error">{problem}</p>}
    </article>
  );
}

export const Algorithms = memo(function Algorithms() {
  const algorithms = useEngine((store) => store.snapshot?.algorithms);
  return (
    <Panel title="Algorithms" span={3} tone="control">
      {algorithms === undefined ? (
        <p className="muted">waiting for the engine</p>
      ) : (
        <div className="algorithms">
          {algorithms.map((view) => (
            <Card key={view.key} view={view} />
          ))}
        </div>
      )}
    </Panel>
  );
});
