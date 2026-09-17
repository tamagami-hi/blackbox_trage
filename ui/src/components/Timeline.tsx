import type { EngineEvent } from "../types/api";
import { Panel } from "./Panel";

const clock = new Intl.DateTimeFormat("en-IN", {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hour12: false,
  timeZone: "Asia/Kolkata",
});

export function Timeline({ events }: { events: EngineEvent[] }) {
  const newestFirst = [...events].reverse();

  return (
    <Panel title="Recent events">
      {newestFirst.length === 0 ? (
        <p className="muted">nothing has happened yet</p>
      ) : (
        <ol className="timeline">
          {newestFirst.map((event, index) => (
            <li key={`${event.at_ms}-${index}`} data-kind={event.kind}>
              <time dateTime={new Date(event.at_ms).toISOString()}>
                {clock.format(new Date(event.at_ms))}
              </time>
              <span className="kind">{event.kind}</span>
              <span>{event.text}</span>
            </li>
          ))}
        </ol>
      )}
    </Panel>
  );
}
