import { useEffect, useState } from "react";
import { api } from "../../api/client";
import { Panel } from "../../components/Panel";
import { CompletedTrades, FailedTrades, OpenTrades } from "../telemetry/Cycles";
import { Opportunities } from "../telemetry/Opportunities";
import { Postbacks } from "../telemetry/Postbacks";
import { CountsAndRates, ProfitAndLoss } from "../telemetry/Summary";
import { useEngine } from "../../stores/engine";
import type { CollectorView, TradeDay } from "../../types/api";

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

function projection(collector: CollectorView | null): string {
  if (collector === null || collector.runs === 0) {
    return "nothing collected yet";
  }
  if (!collector.database_configured) {
    return "no database; the journal is the history";
  }
  if (collector.projection_error !== null) {
    return `${collector.journal_records - collector.projected_records} records wait: ${collector.projection_error}`;
  }
  return `${collector.projected_records} of ${collector.journal_records} records of ${collector.day ?? "today"}`;
}

function notices(collector: CollectorView | null): string {
  if (collector === null || collector.runs === 0) {
    return "nothing collected yet";
  }
  return collector.notice_error === null
    ? `sent through record ${collector.notified_seq}`
    : `held for retry: ${collector.notice_error}`;
}

export function TradeTelemetry() {
  const [day, setDay] = useState(TODAY);
  const { read, problem } = useTradeDay(day);
  const collector = useEngine((store) => store.snapshot?.collector ?? null);
  const missed = useEngine((store) => store.snapshot?.missed ?? null);
  const opportunities = useEngine((store) => store.snapshot?.opportunities ?? null);

  const chooser = (
    <span className="profile-head">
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
    </span>
  );

  if (read === null) {
    return (
      <div className="grid">
        <Panel title="Trading day" span={12} tone="control" aside={chooser}>
          {problem === null ? (
            <p className="muted">reading the execution journal</p>
          ) : (
            <p className="error">{problem}</p>
          )}
        </Panel>
      </div>
    );
  }

  return (
    <div className="grid">
      {problem === null && read.damage === null && read.torn_tail === null ? null : (
        <Panel title="Journal" span={12} tone="control">
          {problem === null ? null : <p className="error">{problem}</p>}
          {read.damage === null ? null : <p className="error">{read.damage}</p>}
          {read.torn_tail === null ? null : (
            <p className="muted">the last record was cut off and is not shown: {read.torn_tail}</p>
          )}
        </Panel>
      )}
      <CountsAndRates
        read={read}
        missed={missed ?? { distinct: 0, recent: [] }}
        today={day === TODAY}
        aside={chooser}
        collected={[
          ["journal", `${read.day} · ${read.journal_records} records`],
          ["projected to PostgreSQL", projection(collector)],
          ["trade notifications", notices(collector)],
        ]}
      />
      <ProfitAndLoss read={read} />
      <Opportunities
        view={opportunities ?? { qualifying: 0, near: 0, pass_at_ms: 0, empty_reason: null, rows: [] }}
        today={day === TODAY}
      />
      <OpenTrades cycles={read.cycles} />
      <CompletedTrades cycles={read.cycles} />
      <FailedTrades cycles={read.cycles} />
      <Postbacks postbacks={read.postbacks} />
    </div>
  );
}
