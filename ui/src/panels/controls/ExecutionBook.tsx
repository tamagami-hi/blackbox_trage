import { memo, useState } from "react";
import { api } from "../../api/client";
import { Facts, Group, Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { useEngine } from "../../stores/engine";
import type { ExecutionView, HeldBoxView, ResidualBoxView } from "../../types/api";
import { FundsGroup } from "./FundsGroup";

const legs = (units: number[]): string => units.join(" / ");

function Held({ label, rows, total }: { label: string; rows: HeldBoxView[]; total: number }) {
  if (total === 0) {
    return null;
  }
  return (
    <Group label={label}>
      <table className="limits">
        <thead>
          <tr>
            <th>intent</th>
            <th>state</th>
            <th className="n">filled per leg</th>
            <th className="n">cached</th>
            <th className="n">exact</th>
            <th className="n">reserved</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.intent}>
              <td>{row.intent}</td>
              <td>{row.state}</td>
              <td className="n">
                {legs(row.filled_units)} of {row.requested_units}
              </td>
              <td className="n">{row.margin_cached ?? "not recorded"}</td>
              <td className="n">{row.margin_exact ?? "unmeasured"}</td>
              <td className="n">{row.margin_held}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {rows.length < total ? (
        <p className="muted">
          showing {rows.length} of {total}
        </p>
      ) : null}
    </Group>
  );
}

function Residual({ rows }: { rows: ResidualBoxView[] }) {
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  if (rows.length === 0) {
    return null;
  }

  const unwind = async (intent: string) => {
    setBusy(intent);
    setProblem(null);
    try {
      await api.requestUnwind(intent);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(null);
    }
  };

  return (
    <Group label="Awaiting an unwind">
      <table className="limits">
        <thead>
          <tr>
            <th>intent</th>
            <th className="n">residual per leg</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.intent}>
              <td>{row.intent}</td>
              <td className="n">{legs(row.residual_units)}</td>
              <td className="n">
                <button
                  type="button"
                  disabled={row.requested || busy === row.intent}
                  aria-label={`unwind ${row.intent}`}
                  onClick={() => void unwind(row.intent)}
                >
                  {row.requested ? "unwind requested" : "unwind"}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted">
        An unwind offsets the confirmed residual at the reversed side and may
        close at a loss. Margin is released only once the residual reaches zero.
      </p>
      {problem === null ? null : <p className="error">{problem}</p>}
    </Group>
  );
}

function Refusals({ view }: { view: ExecutionView }) {
  const rows: [string, number][] = (
    [
      ["refused, engine stopped", view.commands_refused_stopped],
      ["entries refused while draining", view.entries_refused_draining],
      ["refused, live trading off", view.commands_refused_live_off],
      ["refused, day's orders spent", view.commands_refused_order_day],
      ["duplicate entries refused", view.entries_refused_duplicate],
      ["entries refused, exact margin over headroom", view.entries_refused_exact_margin],
      ["exits for an unknown box", view.exits_refused_unknown],
      ["unwinds for an unknown box", view.unwinds_refused_unknown],
    ] as [string, number][]
  ).filter(([, count]) => count > 0);
  if (rows.length === 0) {
    return null;
  }
  return (
    <Group label="Refused">
      <Facts tight rows={rows.map(([label, count]) => [label, String(count)])} />
    </Group>
  );
}

function BrokerUpdates({ view }: { view: ExecutionView }) {
  if (
    view.broker_updates === 0 &&
    view.status_reads === 0 &&
    view.rewinds === 0 &&
    view.retries === 0
  ) {
    return null;
  }
  return (
    <Group label="Broker updates">
      <Facts
        tight
        rows={[
          ["received", String(view.broker_updates)],
          ["naming no order on the book", String(view.broker_updates_unmatched)],
          ["conflicting, read back before use", String(view.broker_conflicts)],
          ["status reads at the poll share", String(view.status_reads)],
          ["rewinds at the rewind share", String(view.rewinds)],
          ["failed legs placed again", String(view.retries)],
          ["retries for an attempt already past", String(view.retries_stale)],
        ]}
      />
    </Group>
  );
}

function Ledger({ view }: { view: ExecutionView }) {
  return (
    <Group label="Today">
      <Facts
        tight
        rows={[
          ["journal", `${view.day ?? "no day"} · ${view.journal_records} records`],
          ["committed margin", view.committed_margin ?? "nothing held"],
          ["realised gains", view.realised_gains],
          ["realised losses", view.realised_losses],
          [
            "entries",
            `${view.entries_accepted} accepted · ${view.entries_established} established · ${view.entries_aborted} aborted · ${view.entries_missed} missed after fill`,
          ],
          ["exits", `${view.exits_accepted} accepted · ${view.exits_settled} settled`],
          [
            "unwinds",
            `${view.unwinds_requested} requested · ${view.unwinds_flattened} flat`,
          ],
          ["failures", String(view.failures)],
        ]}
      />
    </Group>
  );
}

export const ExecutionBook = memo(function ExecutionBook() {
  const view = useEngine((store) => store.snapshot?.execution ?? null);

  if (view === null) {
    return (
      <Panel title="Execution" span={6} tone="ledger">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Execution"
      span={6}
      tone="ledger"
      aside={
        <>
          <Pill tone={view.mode === "live" ? "live" : "neutral"}>
            {view.mode === "" ? "no mode yet" : view.mode}
          </Pill>
          <Pill tone={view.recovered ? "good" : view.recovery_failed === null ? "busy" : "bad"}>
            {view.recovered ? "replayed" : view.recovery_failed === null ? "not replayed" : "unreplayable"}
          </Pill>
        </>
      }
    >
      {view.recovery_failed === null ? null : (
        <p className="error">
          the execution journal for {view.day ?? "today"} will not replay: {view.recovery_failed}
        </p>
      )}
      {view.torn_tail === null ? null : (
        <p className="muted">
          a torn tail was cut when the journal opened ({view.discarded_bytes} bytes):{" "}
          {view.torn_tail}
        </p>
      )}
      <Ledger view={view} />
      <Held label="Unresolved exposure" rows={view.unresolved} total={view.unresolved_boxes} />
      <Residual rows={view.residual} />
      <Held label="Open" rows={view.open} total={view.open_boxes} />
      <FundsGroup funds={view.funds} />
      <BrokerUpdates view={view} />
      <Refusals view={view} />
    </Panel>
  );
});
