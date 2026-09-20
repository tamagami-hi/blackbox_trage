import { memo, useState } from "react";
import { api } from "../api/client";
import { Hint } from "../components/Hint";
import { Panel } from "../components/Panel";
import { useEngine } from "../stores/engine";
import type { SwitchView } from "../types/api";

const DANGEROUS = new Set(["live_trading", "kill_switch"]);

function Row({
  entry,
  busy,
  onToggle,
}: {
  entry: SwitchView;
  busy: boolean;
  onToggle: (entry: SwitchView) => void;
}) {
  const disabled = busy || !entry.available || entry.locked;
  return (
    <div className="switch">
      <span className="switch-name">
        <span>{entry.label}</span>
      </span>
      <Hint label={entry.label} text={entry.description} />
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
      {entry.reason === "" ? null : (
        <span className="switch-reason">{entry.reason}</span>
      )}
    </div>
  );
}

export const ControlSwitches = memo(function ControlSwitches() {
  const switches = useEngine((store) => store.snapshot?.switches ?? null);
  const [busy, setBusy] = useState<string | null>(null);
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

  return (
    <Panel title="Control switches" span={3} tone="control" actionable>
      {switches === null ? (
        <p className="muted">waiting for the engine</p>
      ) : (
        <div className="switches">
          {switches.map((entry) => (
            <Row
              key={entry.key}
              entry={entry}
              busy={busy === entry.key}
              onToggle={toggle}
            />
          ))}
        </div>
      )}
      {problem === null ? null : <p className="error">{problem}</p>}
    </Panel>
  );
});
