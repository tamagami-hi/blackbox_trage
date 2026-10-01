import { useState } from "react";
import { api } from "../api/client";
import { Row, clockOf, minuteOf } from "../components/Field";
import { Panel } from "../components/Panel";
import { useEngine, useSpectator } from "../stores/engine";
import type { CalendarView } from "../types/api";

const NO_CALENDAR: CalendarView = { holidays: [], sessions: [], file_holidays: 0 };

export function reason(cause: unknown): string {
  const text = String(cause).replace(/^Error: /, "");
  try {
    const parsed = JSON.parse(text) as { detail?: string };
    return parsed.detail ?? text;
  } catch {
    return text;
  }
}

function useCalendar(): CalendarView {
  return useEngine((store) => store.snapshot?.calendar ?? NO_CALENDAR);
}

function useAction() {
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async (action: () => Promise<unknown>): Promise<boolean> => {
    setBusy(true);
    setProblem(null);
    try {
      await action();
      return true;
    } catch (cause) {
      setProblem(reason(cause));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { problem, busy, run };
}

function Remove({ day, onRemove, disabled }: { day: string; onRemove: () => void; disabled: boolean }) {
  return (
    <button
      type="button"
      className="calendar-remove"
      aria-label={`remove ${day}`}
      onClick={onRemove}
      disabled={disabled}
    >
      remove
    </button>
  );
}

export function SpecialHolidays() {
  const calendar = useCalendar();
  const spectator = useSpectator();
  const { problem, busy, run } = useAction();
  const [day, setDay] = useState("");

  return (
    <Panel title="Special holidays" span={3} tone="control">
      <p className="muted calendar-note">
        Saturdays and Sundays are always closed
        {calendar.file_holidays > 0 ? `; ${calendar.file_holidays} more come from the holidays file` : ""}.
        A day added here closes the market for the engine.
      </p>
      <Row label="date">
        <input
          type="date"
          className="rate calendar-input"
          aria-label="holiday date"
          value={day}
          onChange={(event) => setDay(event.target.value)}
        />
      </Row>
      <button
        type="button"
        className="action primary calendar-add"
        disabled={busy || spectator || day === ""}
        onClick={async () => {
          if (await run(() => api.addHoliday(day))) setDay("");
        }}
      >
        <span className="action-label">Add holiday</span>
      </button>
      {problem === null ? null : <p className="error">{problem}</p>}
      {calendar.holidays.length === 0 ? (
        <p className="muted">no special holiday</p>
      ) : (
        <ul className="calendar-list" aria-label="special holidays">
          {calendar.holidays.map((holiday) => (
            <li key={holiday}>
              <span>{holiday}</span>
              <Remove
                day={holiday}
                disabled={busy || spectator}
                onRemove={() => void run(() => api.removeCalendarDay(holiday))}
              />
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}

export function SpecialSessions() {
  const calendar = useCalendar();
  const spectator = useSpectator();
  const { problem, busy, run } = useAction();
  const [day, setDay] = useState("");
  const [opens, setOpens] = useState("09:15");
  const [closes, setCloses] = useState("15:30");
  const opensMinute = minuteOf(opens);
  const closesMinute = minuteOf(closes);
  const ready = day !== "" && opensMinute !== null && closesMinute !== null;

  return (
    <Panel title="Special trading days" span={3} tone="control">
      <p className="muted calendar-note">
        A day the exchange opens outside the usual calendar, such as a weekend session. Entries stop
        and boxes close the same minutes before its close as on a normal day.
      </p>
      <Row label="date">
        <input
          type="date"
          className="rate calendar-input"
          aria-label="session date"
          value={day}
          onChange={(event) => setDay(event.target.value)}
        />
      </Row>
      <Row label="opens" note="IST">
        <input
          type="time"
          className="rate calendar-input"
          aria-label="session opens"
          value={opens}
          onChange={(event) => setOpens(event.target.value)}
        />
      </Row>
      <Row label="closes" note="IST">
        <input
          type="time"
          className="rate calendar-input"
          aria-label="session closes"
          value={closes}
          onChange={(event) => setCloses(event.target.value)}
        />
      </Row>
      <button
        type="button"
        className="action primary calendar-add"
        disabled={busy || spectator || !ready}
        onClick={async () => {
          if (opensMinute === null || closesMinute === null) return;
          if (await run(() => api.addSession(day, opensMinute, closesMinute))) setDay("");
        }}
      >
        <span className="action-label">Add trading day</span>
      </button>
      {problem === null ? null : <p className="error">{problem}</p>}
      {calendar.sessions.length === 0 ? (
        <p className="muted">no special trading day</p>
      ) : (
        <ul className="calendar-list" aria-label="special trading days">
          {calendar.sessions.map((session) => (
            <li key={session.day}>
              <span>
                {`${session.day} · ${clockOf(session.opens_minute)}–${clockOf(session.closes_minute)}`}
              </span>
              <Remove
                day={session.day}
                disabled={busy || spectator}
                onRemove={() => void run(() => api.removeCalendarDay(session.day))}
              />
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
