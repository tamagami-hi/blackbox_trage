import { Fragment, useState } from "react";
import { Panel } from "../../components/Panel";
import { Pill, type Tone } from "../../components/Pill";
import { formatClock } from "../../components/Value";
import type { TradeCycle } from "../../types/api";
import { CycleDetail } from "./CycleDetail";

const TONES: Record<string, Tone> = {
  establishing: "busy",
  open: "busy",
  closing: "busy",
  closed: "good",
  aborted: "off",
  unwinding: "warn",
  unwound: "reset",
  needs_intervention: "bad",
};

function Row({ cycle }: { cycle: TradeCycle }) {
  const [open, setOpen] = useState(false);
  return (
    <Fragment>
      <tr>
        <td>
          <button
            type="button"
            aria-expanded={open}
            aria-label={`details for ${cycle.intent}`}
            onClick={() => setOpen(!open)}
          >
            {open ? "hide" : "show"}
          </button>
        </td>
        <td>{formatClock(cycle.opened_at_ms)}</td>
        <td>
          {cycle.symbol} {cycle.lower_strike}/{cycle.upper_strike}
          <div className="muted">
            {cycle.direction} · {cycle.expiry} · {cycle.quantity_units} units
          </div>
        </td>
        <td>
          <Pill tone={TONES[cycle.state] ?? "neutral"}>{cycle.state}</Pill>
        </td>
        <td className="n">{cycle.expected_net}</td>
        <td>{cycle.exit_reason ?? "—"}</td>
        <td className="n">{cycle.realised_net ?? "not realised"}</td>
        <td>{cycle.closed_at_ms === null ? "—" : formatClock(cycle.closed_at_ms)}</td>
      </tr>
      {open ? (
        <tr>
          <td colSpan={8}>
            <CycleDetail cycle={cycle} />
          </td>
        </tr>
      ) : null}
    </Fragment>
  );
}

export function Cycles({ cycles }: { cycles: TradeCycle[] }) {
  return (
    <Panel title="Trade cycles" span={12} tone="ledger">
      {cycles.length === 0 ? (
        <p className="muted">no box was proposed to the executioner on this day</p>
      ) : (
        <table className="limits">
          <thead>
            <tr>
              <th />
              <th>opened</th>
              <th>box</th>
              <th>state</th>
              <th className="n">expected net</th>
              <th>exit</th>
              <th className="n">realised</th>
              <th>closed</th>
            </tr>
          </thead>
          <tbody>
            {cycles.map((cycle) => (
              <Row key={cycle.intent} cycle={cycle} />
            ))}
          </tbody>
        </table>
      )}
    </Panel>
  );
}
