import { useState } from "react";
import { api } from "../api/client";
import { Hint } from "../components/Hint";
import { useEngine, useSpectator } from "../stores/engine";
import type { SwitchKey, SwitchView } from "../types/api";

const DANGEROUS = new Set<SwitchKey>(["live_trading", "kill_switch"]);

export function helpOf(entry: SwitchView): string {
  return entry.reason === ""
    ? entry.description
    : `${entry.description} Unavailable: ${entry.reason}.`;
}

function Row({
  entry,
  busy,
  onToggle,
}: {
  entry: SwitchView;
  busy: boolean;
  onToggle: (entry: SwitchView) => void;
}) {
  const spectator = useSpectator();
  const stranded = !entry.available && (entry.deactivated || !entry.value);
  const disabled = busy || stranded || spectator;
  return (
    <div className="switch">
      <span className="switch-name">
        <span>{entry.label}</span>
        {entry.deactivated ? <span className="switch-lock">deactivated</span> : null}
      </span>
      <Hint label={entry.label} text={helpOf(entry)} />
      <button
        type="button"
        className="toggle"
        data-on={entry.value}
        data-danger={DANGEROUS.has(entry.key)}
        disabled={disabled}
        aria-label={`${entry.label} ${entry.value ? "on" : "off"}`}
        onClick={() => onToggle(entry)}
      >
        {entry.value ? "on" : "off"}
      </button>
    </div>
  );
}

export function SwitchList({
  only,
  compact = false,
}: {
  only?: readonly SwitchKey[];
  compact?: boolean;
}) {
  const switches = useEngine((store) => store.snapshot?.switches);
  const [busy, setBusy] = useState<SwitchKey | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const toggle = async (entry: SwitchView) => {
    setBusy(entry.key);
    setProblem(null);
    try {
      await api.setSwitch(entry.key, !entry.value);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(null);
    }
  };

  if (switches === undefined) {
    return <p className="muted">waiting for the engine</p>;
  }

  const shown =
    only === undefined
      ? switches
      : only.flatMap((key) => switches.filter((entry) => entry.key === key));

  return (
    <>
      <div className="switches" data-compact={compact}>
        {shown.map((entry) => (
          <Row
            key={entry.key}
            entry={entry}
            busy={busy === entry.key}
            onToggle={(chosen) => void toggle(chosen)}
          />
        ))}
      </div>
      {problem === null ? null : <p className="error">{problem}</p>}
    </>
  );
}
