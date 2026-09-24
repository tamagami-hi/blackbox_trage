import { useEffect, useState } from "react";
import { api } from "../api/client";
import { Facts, Panel } from "../components/Panel";
import { Cycles } from "../panels/trades/Cycles";
import { Postbacks } from "../panels/trades/Postbacks";
import { useEngine } from "../stores/engine";
import type { TradeDay } from "../types/api";

const TODAY = "";

function useTradeDay(day: string) {
  const journal = useEngine((store) => store.snapshot?.execution.journal_records ?? 0);
  const postbacks = useEngine((store) => store.snapshot?.feed.postbacks_stored ?? 0);
  const [read, setRead] = useState<TradeDay | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const live = day === TODAY;
  const journalTrigger = live ? journal : -1;
  const postbackTrigger = live ? postbacks : -1;

  useEffect(() => {
    let current = true;
    api
      .trades(day === TODAY ? undefined : day)
      .then((result) => {
        if (current) {
          setRead(result);
          setProblem(null);
        }
      })
      .catch((cause: unknown) => {
        if (current) {
          setProblem(String(cause));
        }
      });
    return () => {
      current = false;
    };
  }, [day, journalTrigger, postbackTrigger]);

  return { read, problem };
}

function count(read: TradeDay, state: string): number {
  return read.cycles.filter((cycle) => cycle.state === state).length;
}

export function TradeTelemetry() {
  const [day, setDay] = useState(TODAY);
  const { read, problem } = useTradeDay(day);

  return (
    <div className="grid">
      <Panel title="Trading day" span={12} tone="control">
        <div className="profile-head">
          <label className="field-label" htmlFor="trade-day">
            day
          </label>
          <select id="trade-day" value={day} onChange={(event) => setDay(event.target.value)}>
            <option value={TODAY}>today · follows the journal</option>
            {(read?.days ?? []).map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
        </div>
        {problem === null ? null : <p className="error">{problem}</p>}
        {read === null ? (
          <p className="muted">reading the execution journal</p>
        ) : (
          <>
            <Facts
              tight
              rows={[
                ["journal", `${read.day} · ${read.journal_records} records`],
                ["boxes", String(read.cycles.length)],
                ["closed", String(count(read, "closed"))],
                ["aborted", String(count(read, "aborted"))],
                ["still open or unresolved", String(read.cycles.filter((cycle) => cycle.realised_net === null && cycle.state !== "aborted").length)],
              ]}
            />
            {read.damage === null ? null : <p className="error">{read.damage}</p>}
            {read.torn_tail === null ? null : (
              <p className="muted">the last record was cut off and is not shown: {read.torn_tail}</p>
            )}
          </>
        )}
      </Panel>
      {read === null ? null : (
        <>
          <Cycles cycles={read.cycles} />
          <Postbacks postbacks={read.postbacks} />
        </>
      )}
    </div>
  );
}
