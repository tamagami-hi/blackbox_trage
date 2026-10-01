import { memo } from "react";
import { Panel } from "../components/Panel";
import { Pill, phaseTone } from "../components/Pill";
import { clockOf } from "../components/Field";
import { formatDuration } from "../components/Value";
import { useEngine } from "../stores/engine";
import { paiseOf, rupeesFrom } from "../box_arbitrage/panels/BudgetLedger";
import { pnlClass } from "../box_arbitrage/telemetry/Cycles";
import type { SocketRow } from "../types/api";

const ALERTING = new Set(["degraded", "halted"]);

export function pnlNow(realised: string | null, unrealised: string | null): string {
  const settled = paiseOf(realised);
  const open = paiseOf(unrealised);
  return settled === null || open === null ? "not priced" : rupeesFrom(settled + open);
}

function Slot({ row }: { row: SocketRow }) {
  const held = row.held_ms_left === null ? "" : `, held ${Math.ceil(row.held_ms_left / 1_000)}s`;
  return (
    <span
      className="socket-slot"
      data-standing={row.standing}
      data-held={row.held_ms_left !== null}
      title={`${row.socket}: ${row.standing}${held}`}
      aria-label={`${row.socket}: ${row.standing}${held}`}
    />
  );
}

export const StatusStrip = memo(function StatusStrip() {
  const snapshot = useEngine((store) => store.snapshot);
  const reasons = useEngine((store) => store.readyReasons);

  if (snapshot === null) {
    return (
      <Panel title="Status" span={12} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const market = snapshot.market;
  const execution = snapshot.profiles_view.active_profile?.execution;
  const switches = new Map(snapshot.switches.map((entry) => [entry.key, entry.value]));
  const live = switches.get("live_trading") === true;
  const killed = switches.get("kill_switch") === true;
  const sockets = snapshot.feed.sockets;
  const alerts =
    snapshot.runtime.nodes.filter((node) => ALERTING.has(node.state)).length + reasons.length;
  const unrealised = snapshot.watcher.marks.unrealised;
  const paper = pnlNow(snapshot.execution.paper.realised_net, unrealised.paper);
  const real = pnlNow(snapshot.execution.live.realised_net, unrealised.live);
  const stops =
    execution === undefined
      ? "no profile applied"
      : `entries stop ${clockOf(execution.entries_stop_ist_minute ?? execution.close_by_ist_minute)} · close-by ${clockOf(execution.close_by_ist_minute)}`;

  return (
    <Panel
      title="Status"
      span={12}
      tone="telemetry"
      aside={<Pill tone={phaseTone(snapshot.phase)}>{snapshot.phase_label}</Pill>}
    >
      <div className="status-strip">
        <span className="status-item">
          engine <strong>{snapshot.watcher.run_state || "idle"}</strong>
        </span>
        <span className="status-item">
          NSE {market?.market_session ?? "—"} · {market?.state_label ?? "—"}
        </span>
        <span className="status-item">{stops}</span>
        <span className="status-item">
          live trading <Pill tone={live ? "live" : "off"}>{live ? "on" : "off"}</Pill>
        </span>
        {killed ? (
          <span className="status-item">
            <Pill tone="bad">kill switch engaged</Pill>
          </span>
        ) : null}
        <span className="status-item">
          websockets{" "}
          <span className="socket-slots">
            {sockets.rows.map((row) => (
              <Slot key={row.socket} row={row} />
            ))}
          </span>{" "}
          {sockets.counted} of {sockets.ceiling}
        </span>
        <span className="status-item">
          P&amp;L now: paper <span className={pnlClass(paper)}>{paper}</span> · live{" "}
          <span className={pnlClass(real)}>{real}</span>
        </span>
        <span className="status-item">
          margin {snapshot.watcher.effective_budget || "—"} · held{" "}
          {snapshot.watcher.committed_margin ?? "nothing"}
        </span>
        <span className="status-item" data-alerting={alerts > 0}>
          alerts {alerts}
        </span>
        <span className="status-item muted">
          {snapshot.version} · up {formatDuration(snapshot.uptime_seconds)}
        </span>
      </div>
      {reasons.length === 0 ? null : (
        <ul className="status-blocked" aria-label="why the engine is not ready">
          {reasons.map((reason) => (
            <li key={reason}>{reason}</li>
          ))}
        </ul>
      )}
    </Panel>
  );
});
