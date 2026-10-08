import { useState } from "react";
import { api } from "../api/client";
import { useEngine, useSpectator } from "../stores/engine";
import { Facts, Panel } from "../components/Panel";

type Action = "manual" | "automated" | "cached" | "helper";

export function LoginPanel() {
  const snapshot = useEngine((store) => store.snapshot);
  const [running, setRunning] = useState<Action | null>(null);
  const spectator = useSpectator();
  const [problem, setProblem] = useState<string | null>(null);

  const login = snapshot?.login ?? null;
  const helper = snapshot?.helper ?? null;
  const liveTrading =
    snapshot?.switches.find((entry) => entry.key === "live_trading")?.value ?? false;
  const killed = snapshot?.switches.find((entry) => entry.key === "kill_switch")?.value ?? false;
  const killBlock = "the kill switch is engaged, so neither account logs in; lift it to log in";
  const automationPermitted =
    snapshot?.switches.find((entry) => entry.key === "broker_automated_login")?.value ?? false;

  const start = async (action: Action) => {
    setRunning(action);
    setProblem(null);
    try {
      if (action === "helper") {
        await api.requestHelperLogin();
      } else if (action === "automated") {
        await api.requestAutomatedLogin();
      } else if (action === "cached") {
        await api.requestCachedLogin();
      } else {
        await api.requestLogin();
      }
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setRunning(null);
    }
  };

  const pending = login?.pending ?? false;
  const cached = login?.cached_session ?? null;
  const automatedBlock = killed
    ? killBlock
    : liveTrading
      ? "live trading is on; turn Live Trading off first"
      : !automationPermitted
        ? "the broker automated login switch is off; turn it on, or log in manually"
        : login !== null && !login.browser_configured
          ? "DHAN_BROWSER_URL is not set, so there is no sidecar to call"
          : null;
  const cachedBlock = killed
    ? killBlock
    : cached === null
      ? "no cached access token on disk, or it has expired"
      : null;

  return (
    <Panel title="Dhan login" span={3} tone="control">
      <Facts
        rows={[
          [
            "state",
            login === null
              ? "—"
              : login.pending
                ? "in progress"
                : login.waiting_for_window
                  ? `waiting ${login.waiting_for_window}`
                  : "idle",
          ],
          ["window", login?.window ?? "—"],
          [
            "browser",
            login === null ? "—" : login.browser_configured ? "automated" : "manual only",
          ],
          [
            "TOTP seed",
            login === null ? "—" : login.totp_configured ? "configured" : "not configured",
          ],
          ["attempts", login?.attempts ?? "—"],
          ["failures", login?.failures ?? "—"],
          [
            "cached token",
            cached === null
              ? "none"
              : `${cached.valid_for} left · ${cached.obtained_today ? "today" : "earlier day"}`,
          ],
        ]}
      />

      {login?.consent_url ? (
        <p className="consent">
          <a href={login.consent_url} target="_blank" rel="noreferrer noopener">
            Open the Dhan consent page
          </a>
        </p>
      ) : null}

      {login?.last_error ? <p className="error">{login.last_error}</p> : null}
      {problem === null ? null : <p className="error">{problem}</p>}

      <div className="actions">
        <button
          type="button"
          className="action primary"
          onClick={() => start("automated")}
          disabled={running !== null || pending || spectator || automatedBlock !== null}
          title={automatedBlock ?? "Runs the sidecar now, outside the login window if need be"}
        >
          <span className="action-label">
            {running === "automated" ? "starting…" : "Run automated login"}
          </span>
          <span className="action-note">sidecar drives it · any time</span>
        </button>

        <button
          type="button"
          className="action"
          onClick={() => start("cached")}
          disabled={running !== null || pending || spectator || cachedBlock !== null}
          title={cachedBlock ?? "Starts the flow from the cached token; spends no consent"}
        >
          <span className="action-label">
            {running === "cached" ? "starting…" : "Start from today's cached authentication"}
          </span>
          <span className="action-note">
            {cached === null ? "no cached token" : `${cached.valid_for} left · no consent spent`}
          </span>
        </button>

        <button
          type="button"
          className="action"
          onClick={() => start("manual")}
          disabled={running !== null || pending || spectator || killed}
          title={killed ? killBlock : "Publishes a consent URL for you to open; five minutes to finish"}
        >
          <span className="action-label">
            {running === "manual" ? "requesting…" : "Start a fresh login"}
          </span>
          <span className="action-note">you open the consent page</span>
        </button>
        {helper === null || !helper.configured ? null : (
          <button
            type="button"
            className="action"
            onClick={() => start("helper")}
            disabled={running !== null || spectator || killed || helper.state === "logging_in"}
            title={killed ? killBlock : "Logs the helper account in now through the sidecar; it never places orders"}
          >
            <span className="action-label">
              {running === "helper" ? "requesting…" : "Log the helper account in"}
            </span>
            <span className="action-note">{`helper: ${helper.state.replace("_", " ")}`}</span>
          </button>
        )}
      </div>

      {automatedBlock === null ? null : <p className="hint-note">{automatedBlock}</p>}
      {cachedBlock === null || cachedBlock === automatedBlock ? null : (
        <p className="hint-note">{cachedBlock}</p>
      )}
    </Panel>
  );
}
