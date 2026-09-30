import { memo, useEffect, useState } from "react";
import { api } from "../api/client";
import { Panel } from "../components/Panel";
import { formatClock } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { ActivityRecord, ActivitySeverity } from "../types/api";
import { ScrollTable } from "../components/ScrollTable";

const WEEKDAYS = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
];

export function weekdayOf(day: string): string {
  const parsed = Date.parse(`${day}T00:00:00Z`);
  if (Number.isNaN(parsed)) {
    return "";
  }
  return WEEKDAYS[new Date(parsed).getUTCDay()] ?? "";
}

function Rows({ records }: { records: ActivityRecord[] }) {
  if (records.length === 0) {
    return (
      <tbody>
        <tr>
          <td colSpan={3} className="muted">
            nothing recorded
          </td>
        </tr>
      </tbody>
    );
  }
  const newestFirst = [...records].reverse();
  return (
    <tbody>
      {newestFirst.map((record, index) => (
        <tr key={`${record.at_ms}-${index}`} data-severity={record.severity}>
          <td>{formatClock(record.at_ms)}</td>
          <td>
            <span className="log-type" data-severity={record.severity}>
              {record.severity}
            </span>
          </td>
          <td>{record.text}</td>
        </tr>
      ))}
    </tbody>
  );
}

function Day({ day }: { day: string }) {
  const [records, setRecords] = useState<ActivityRecord[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const open = async () => {
    if (records !== null) {
      return;
    }
    try {
      const answer = await api.activity(day);
      setRecords(answer.records ?? []);
    } catch (cause) {
      setProblem(String(cause));
    }
  };

  return (
    <details className="log-day" onToggle={(event) => {
      if ((event.currentTarget as HTMLDetailsElement).open) {
        void open();
      }
    }}>
      <summary>
        {day} | {weekdayOf(day)} | activities
      </summary>
      {problem === null ? null : <p className="error">{problem}</p>}
      {records === null ? (
        <p className="muted" style={{ padding: "0.375rem 0.625rem" }}>
          loading
        </p>
      ) : (
        <ScrollTable className="log-table" rows={records.length} order="newest first">
          <thead>
            <tr>
              <th>time</th>
              <th>type</th>
              <th>context</th>
            </tr>
          </thead>
          <Rows records={records} />
        </ScrollTable>
      )}
    </details>
  );
}

export const ActivityLog = memo(function ActivityLog() {
  const events = useEngine((store) => store.snapshot?.events ?? null);
  const [days, setDays] = useState<string[]>([]);
  const [retention, setRetention] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .activity()
      .then((answer) => {
        if (!cancelled) {
          setDays(answer.days);
          setRetention(answer.retention_days);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const live = (events ?? []).slice(-40).reverse();

  return (
    <Panel
      title="Logs and recent activity"
      span={12}
      aside={
        retention === null ? null : (
          <span className="mode">{retention} day retention</span>
        )
      }
    >
      <div className="log-split">
        <section aria-labelledby="log-today">
          <h3 id="log-today" className="log-heading">
            Today, as it happens
          </h3>
            <ScrollTable className="log-table" rows={live.length} order="newest first">
              <thead>
                <tr>
                  <th>time</th>
                  <th>type</th>
                  <th>context</th>
                </tr>
              </thead>
              <tbody>
                {live.length === 0 ? (
                  <tr>
                    <td colSpan={3} className="muted">
                      nothing yet this session
                    </td>
                  </tr>
                ) : (
                  live.map((event, index) => (
                    <tr key={`${event.at_ms}-${index}`} data-severity={event.severity}>
                      <td>{formatClock(event.at_ms)}</td>
                      <td>
                        <span
                          className="log-type"
                          data-severity={event.severity as ActivitySeverity}
                        >
                          {event.severity}
                        </span>
                      </td>
                      <td>{event.text}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </ScrollTable>
        </section>
        <section aria-labelledby="log-days">
          <h3 id="log-days" className="log-heading">
            Day by day
          </h3>
          {days.length === 0 ? (
            <p className="muted">no journal days on disk yet</p>
          ) : (
            <div className="log-days">
              {days.map((day) => (
                <Day key={day} day={day} />
              ))}
            </div>
          )}
        </section>
      </div>
    </Panel>
  );
});
