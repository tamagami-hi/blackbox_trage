import { useState } from "react";
import { api } from "../../api/client";
import { ModeBadge, modeOf } from "../../components/Mode";
import { useEngine, useSpectator } from "../../stores/engine";

export interface ExitConditions {
  spectator: boolean;
  killed: boolean;
  stopped: boolean;
  open: boolean;
  requested: boolean;
}

export function exitRefusal(conditions: ExitConditions): string | null {
  if (conditions.requested) {
    return "exit requested";
  }
  if (conditions.spectator) {
    return "spectator: the console changes nothing";
  }
  if (conditions.killed) {
    return "the kill switch is engaged";
  }
  if (conditions.stopped) {
    return "execution is stopped";
  }
  if (!conditions.open) {
    return "only an open box can be closed by hand";
  }
  return null;
}

export function ExitNow({
  intent,
  mode,
  pnl,
  open,
}: {
  intent: string;
  mode: string;
  pnl: string | null;
  open: boolean;
}) {
  const [armed, setArmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const spectator = useSpectator();
  const killed = useEngine(
    (store) =>
      store.snapshot?.switches.find((toggle) => toggle.key === "kill_switch")?.value ?? false,
  );
  const runState = useEngine((store) => store.snapshot?.watcher.run_state ?? "stopped");
  const requested = useEngine((store) => store.snapshot?.execution.exit_requested ?? null);

  const refusal = exitRefusal({
    spectator,
    killed,
    stopped: runState === "stopped",
    open,
    requested: (requested ?? []).includes(intent),
  });

  const send = async () => {
    setBusy(true);
    setProblem(null);
    try {
      await api.exit(intent);
      setArmed(false);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(false);
    }
  };

  if (refusal !== null) {
    return (
      <span className="live-exit">
        <button type="button" disabled aria-label={`exit ${intent}`}>
          exit now
        </button>
        <span className="live-exit-reason">{refusal}</span>
      </span>
    );
  }

  return (
    <span className="live-exit">
      {armed ? (
        <>
          <button
            type="button"
            disabled={busy}
            aria-label={`confirm exit for ${intent}`}
            onClick={() => void send()}
          >
            confirm exit
          </button>
          <button type="button" disabled={busy} onClick={() => setArmed(false)}>
            keep it
          </button>
          <span className="live-exit-confirm">
            closing {intent} <ModeBadge mode={modeOf(mode)} short /> at{" "}
            {pnl ?? "an unpriced book"} — it goes whatever the P&amp;L, at the profile's order
            type, never at market
          </span>
        </>
      ) : (
        <button type="button" aria-label={`exit ${intent}`} onClick={() => setArmed(true)}>
          exit now
        </button>
      )}
      {problem === null ? null : <span className="live-exit-reason">{problem}</span>}
    </span>
  );
}
