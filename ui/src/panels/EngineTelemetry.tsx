import { memo } from "react";
import { Facts, Panel } from "../components/Panel";
import { Pill, marketTone, phaseTone } from "../components/Pill";
import { formatDuration, formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";

export const EngineTelemetry = memo(function EngineTelemetry() {
  const snapshot = useEngine((store) => store.snapshot);
  const reasons = useEngine((store) => store.readyReasons);

  if (snapshot === null) {
    return (
      <Panel title="Engine telemetry" span={6} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const market = snapshot.market;

  return (
    <Panel
      title="Engine telemetry"
      span={6}
      tone="telemetry"
      aside={<Pill tone={phaseTone(snapshot.phase)}>{snapshot.phase_label}</Pill>}
    >
      <div className="split">
        <Facts
          rows={[
            ["detail", snapshot.detail === "" ? <span className="value waiting">—</span> : snapshot.detail],
            [
              "market",
              market === null ? (
                <span className="value waiting">—</span>
              ) : (
                <Pill tone={marketTone(market.state)}>{market.state_label}</Pill>
              ),
            ],
            ["version", `${snapshot.version} (${snapshot.profile})`],
            ["uptime", formatDuration(snapshot.uptime_seconds)],
            ["trading day", snapshot.as_of ?? <span className="value waiting">—</span>],
            [
              "next trading day",
              market?.next_trading_day ?? <span className="value waiting">—</span>,
            ],
            [
              "until next session",
              market?.until_next_session ?? <span className="value waiting">—</span>,
            ],
            ["login window", market?.login_window ?? "—"],
            ["NSE derivatives session", market?.market_session ?? "—"],
            ["engine stops at", market?.engine_stops_at ?? "—"],
            ["feed closes at", market?.feed_closes_at ?? "—"],
            ["resets at", market?.resets_at ?? "—"],
            [
              "holidays configured",
              market === null ? "—" : formatInteger(market.holidays_configured),
            ],
          ]}
        />

        <aside className="readiness">
          <span className="group-label">
            {reasons.length === 0 ? "Readiness" : `Blocking readiness · ${reasons.length}`}
          </span>
          {reasons.length === 0 ? (
            <p className="ready-clear">every gate is open</p>
          ) : (
            <ul className="blockers">
              {reasons.map((reason) => (
                <li key={reason}>{reason}</li>
              ))}
            </ul>
          )}
        </aside>
      </div>
    </Panel>
  );
});
