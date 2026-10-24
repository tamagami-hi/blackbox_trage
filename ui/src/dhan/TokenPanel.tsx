import { useState } from "react";
import { api } from "../api/client";
import { useEngine, useSpectator } from "../stores/engine";
import { Facts, Panel } from "../components/Panel";
import type { TokenView } from "../types/api";

type Action = "fetch" | "cached";

export const KILLED_NO_TOKEN =
  "the kill switch is engaged, so no token is fetched; lift it to fetch one";

export function tokenState(token: TokenView | null): string {
  if (token === null) {
    return "—";
  }
  if (token.pending) {
    return "fetching";
  }
  if (token.stopped !== null) {
    return "stopped until you fetch";
  }
  if (token.waiting_for_fetch !== null) {
    return `waiting ${token.waiting_for_fetch}`;
  }
  return "idle";
}

export function TokenPanel() {
  const token = useEngine((store) => store.snapshot?.token ?? null);
  const killed = useEngine(
    (store) =>
      store.snapshot?.switches.find((entry) => entry.key === "kill_switch")?.value ?? false,
  );
  const spectator = useSpectator();
  const [running, setRunning] = useState<Action | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const start = async (action: Action) => {
    setRunning(action);
    setProblem(null);
    try {
      if (action === "cached") {
        await api.startFromCachedToken();
      } else {
        await api.fetchToken();
      }
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setRunning(null);
    }
  };

  const pending = token?.pending ?? false;
  const cached = token?.cached ?? null;
  const busy = running !== null || pending || spectator || killed;
  const cachedBlock = killed
    ? KILLED_NO_TOKEN
    : cached === null
      ? "no cached token on disk, or it expires within five minutes"
      : null;

  return (
    <Panel title="Dhan token" span={3} tone="control">
      <Facts
        rows={[
          ["source", "broker login service"],
          ["state", tokenState(token)],
          ["fetched daily from", token?.fetch_at ?? "—"],
          ["attempts", token?.attempts ?? "—"],
          ["failures", token?.failures ?? "—"],
          [
            "cached token",
            cached === null
              ? "none"
              : `${cached.valid_for} left · ${cached.obtained_today ? "today" : "earlier day"}`,
          ],
        ]}
      />

      {token?.stopped ? <p className="error">{token.stopped}</p> : null}
      {token?.last_error && token.last_error !== token.stopped ? (
        <p className="error">{token.last_error}</p>
      ) : null}
      {problem === null ? null : <p className="error">{problem}</p>}

      <div className="actions">
        <button
          type="button"
          className="action primary"
          onClick={() => start("fetch")}
          disabled={busy}
          title={
            killed
              ? KILLED_NO_TOKEN
              : "Asks the broker login service for the token now, and clears a stop left by a refusal"
          }
        >
          <span className="action-label">
            {running === "fetch" ? "requesting…" : "Fetch the token now"}
          </span>
          <span className="action-note">from the broker login service</span>
        </button>

        <button
          type="button"
          className="action"
          onClick={() => start("cached")}
          disabled={busy || cachedBlock !== null}
          title={cachedBlock ?? "Starts from the cached token without asking the service"}
        >
          <span className="action-label">
            {running === "cached" ? "starting…" : "Start from the cached token"}
          </span>
          <span className="action-note">
            {cached === null ? "no cached token" : `${cached.valid_for} left`}
          </span>
        </button>
      </div>

      {killed ? <p className="hint-note">{KILLED_NO_TOKEN}</p> : null}
    </Panel>
  );
}
