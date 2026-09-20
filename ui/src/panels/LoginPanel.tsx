import { useState } from "react";
import { api } from "../api/client";
import { useEngine } from "../stores/engine";
import { Facts, Panel } from "../components/Panel";

export function LoginPanel() {
  const snapshot = useEngine((store) => store.snapshot);
  const [requesting, setRequesting] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const login = snapshot?.login ?? null;

  const start = async () => {
    setRequesting(true);
    setProblem(null);
    try {
      await api.requestLogin();
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setRequesting(false);
    }
  };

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

      <button type="button" onClick={start} disabled={requesting || login?.pending}>
        {requesting ? "requesting…" : "Start a fresh login"}
      </button>
    </Panel>
  );
}
