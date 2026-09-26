import { useState } from "react";
import { api } from "../api/client";
import { useEngine, useSpectator } from "../stores/engine";
import type { TelegramEnrolment } from "../types/api";

function qrSource(svg: string): string {
  return `data:image/svg+xml;base64,${btoa(svg)}`;
}

function Enrolment({
  enrolment,
  onDone,
}: {
  enrolment: TelegramEnrolment;
  onDone: () => void;
}) {
  return (
    <div className="telegram-enrolment">
      <img src={qrSource(enrolment.svg)} alt="authenticator enrolment QR" />
      <p>
        Scan this into an authenticator app now. It is shown once and never again; closing it or
        reloading the page loses it.
      </p>
      <p className="telegram-key">
        key <code>{enrolment.secret}</code>
      </p>
      <button type="button" onClick={onDone}>
        scanned, hide it
      </button>
    </div>
  );
}

export function TelegramControl() {
  const telegram = useEngine((store) => store.snapshot?.telegram);
  const spectator = useSpectator();
  const [shown, setShown] = useState<TelegramEnrolment | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  if (telegram === undefined) {
    return null;
  }

  const enrol = async (reset: boolean) => {
    if (
      reset &&
      !window.confirm(
        "Reset the authenticator? The current codes stop working at once and a new QR is shown once.",
      )
    ) {
      return;
    }
    setBusy(true);
    setProblem(null);
    try {
      const answer = reset ? await api.resetTelegram() : await api.enrolTelegram();
      setShown(answer.enrolment);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="telegram-control">
      <p className="telegram-standing" aria-label="website mode">
        website: {telegram.console_master ? "master" : "spectator"}, set from Telegram
      </p>
      {telegram.operator_configured ? null : (
        <p className="muted">TELEGRAM_OPERATOR_ID is not set, so no one may command the engine</p>
      )}
      {shown === null ? (
        <button
          type="button"
          disabled={busy || spectator}
          onClick={() => void enrol(telegram.code_enrolled)}
        >
          {telegram.code_enrolled ? "reset authenticator" : "show authenticator QR once"}
        </button>
      ) : (
        <Enrolment enrolment={shown} onDone={() => setShown(null)} />
      )}
      {problem === null ? null : <p className="error">{problem}</p>}
    </div>
  );
}
