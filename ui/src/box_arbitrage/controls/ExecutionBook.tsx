import { memo, useState } from "react";
import { api } from "../../api/client";
import { Facts, Group, Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { useEngine, useSpectator } from "../../stores/engine";
import { ModeSplit } from "../../components/Mode";
import type {
  ExecutionView,
  HeldBoxView,
  ModeView,
  ResidualBoxView,
} from "../../types/api";
import { FundsGroup } from "./FundsGroup";
import { ExitNow } from "../telemetry/ExitNow";
import { ScrollTable } from "../../components/ScrollTable";

const legs = (units: number[]): string => units.join(" / ");

function Held({
  label,
  rows,
  total,
  closable = false,
}: {
  label: string;
  rows: HeldBoxView[];
  total: number;
  closable?: boolean;
}) {
  const marks = useEngine(
    (store) => store.snapshot?.watcher.marks.rows ?? null,
  );
  if (total === 0) {
    return null;
  }
  return (
    <Group label={label}>
      <ScrollTable className="limits" rows={rows.length}>
        <thead>
          <tr>
            <th>intent</th>
            <th>state</th>
            <th className="n">filled per leg</th>
            <th className="n">cached</th>
            <th className="n">exact</th>
            <th className="n">reserved</th>
            {closable ? <th className="n">live P&amp;L</th> : null}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const mark =
              (marks ?? []).find((held) => held.intent === row.intent) ?? null;
            return (
              <tr key={row.intent}>
                <td>{row.intent}</td>
                <td>{row.state}</td>
                <td className="n">
                  {legs(row.filled_units)} of {row.requested_units}
                </td>
                <td className="n">{row.margin_cached ?? "not recorded"}</td>
                <td className="n">{row.margin_exact ?? "unmeasured"}</td>
                <td className="n">{row.margin_held}</td>
                {closable ? (
                  <td className="n">
                    {mark === null
                      ? "no mark"
                      : (mark.net_pnl ?? mark.unpriced_reason)}
                    <ExitNow
                      intent={row.intent}
                      mode={mark?.mode ?? "paper"}
                      pnl={mark?.net_pnl ?? null}
                      open={mark !== null && row.state === "open"}
                    />
                  </td>
                ) : null}
              </tr>
            );
          })}
        </tbody>
      </ScrollTable>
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
  const spectator = useSpectator();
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
      <ScrollTable className="limits" rows={rows.length}>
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
                  disabled={row.requested || busy === row.intent || spectator}
                  aria-label={`unwind ${row.intent}`}
                  onClick={() => void unwind(row.intent)}
                >
                  {row.requested ? "unwind requested" : "unwind"}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </ScrollTable>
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
      ["refused, day's orders spent", view.commands_refused_order_day],
      ["duplicate entries refused", view.entries_refused_duplicate],
      ["entries refused: a box on the underlying is mid-way", view.entries_refused_unsettled],
      ["entries refused: stock options are out of live", view.entries_refused_stock_option],
      [
        "entries refused: the order windows must keep every box's closing orders",
        view.entries_refused_order_window,
      ],
      [
        "entries refused, exact margin over headroom",
        view.entries_refused_exact_margin,
      ],
      [
        "entries refused, Dhan's quote did not confirm",
        view.entries_refused_quote,
      ],
      ["entries refused, Dhan's quote could not be read", view.entries_unquoted],
      [
        "entries held, exact margin unmeasured",
        view.entries_margin_unmeasured,
      ],
      [
        "exits held, Dhan's quote did not confirm them",
        view.exits_refused_quote,
      ],
      ["exits held, Dhan's quote could not be read", view.exits_unquoted],
      ["exits for an unknown box", view.exits_refused_unknown],
      ["exits by hand refused", view.exits_refused_request],
      ["unwinds for an unknown box", view.unwinds_refused_unknown],
    ] as [string, number][]
  ).filter(([, count]) => count > 0);
  if (rows.length === 0) {
    return null;
  }
  return (
    <Group label="Refused">
      <Facts
        tight
        rows={rows.map(([label, count]) => [label, String(count)])}
      />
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
          [
            "naming no order on the book",
            String(view.broker_updates_unmatched),
          ],
          ["conflicting, read back before use", String(view.broker_conflicts)],
          ["status reads at the poll share", String(view.status_reads)],
          [
            "rewinds the watcher, Dhan's quote or a restart ordered",
            String(view.rewinds),
          ],
          [
            "of them, by the loss fail-safe",
            String(view.rewinds_fail_safe),
          ],
          ["failed legs placed again at the cycle's quote", String(view.retries)],
          ["fresh Dhan quotes once retries were spent", String(view.requotes)],
          [
            "of them, finishing a box below its gate",
            String(view.requotes_finishing),
          ],
          ["retries for an attempt already past", String(view.retries_stale)],
          [
            "retries rewound by a drain or the close-by",
            String(view.retries_wound_down),
          ],
          [
            "retries waiting out a quote pause",
            String(view.retries_paused),
          ],
        ]}
      />
    </Group>
  );
}

export function modeLedger(tally: ModeView): [string, string][] {
  const unfit = "does not fit the money type";
  return [
    ["realised gains", tally.realised_gains ?? unfit],
    ["realised losses", tally.realised_losses ?? unfit],
    ["realised net", tally.realised_net ?? unfit],
    [
      "boxes",
      `${tally.sent} sent · ${tally.established} established · ${tally.settled} settled`,
    ],
    [
      "ended flat or still open",
      `${tally.aborted} aborted · ${tally.unwound} unwound · ${tally.open} open or unresolved`,
    ],
  ];
}

function Ledger({ view }: { view: ExecutionView }) {
  return (
    <Group label="Today">
      <Facts
        tight
        rows={[
          [
            "journal",
            `${view.day ?? "no day"} · ${view.journal_records} records`,
          ],
          [
            "committed margin, both modes",
            view.committed_margin ?? "nothing held",
          ],
        ]}
      />
      <ModeSplit
        render={(mode) => <Facts tight rows={modeLedger(view[mode])} />}
      />
      <Group label="Executioner commands this session, paper and live together">
        <Facts
          tight
          rows={[
            [
              "entries",
              `${view.entries_accepted} accepted · ${view.entries_established} established · ${view.entries_aborted} aborted · ${view.entries_missed} missed after fill`,
            ],
            [
              "exits",
              `${view.exits_accepted} accepted · ${view.exits_settled} settled · ${view.exits_requested} asked for by hand`,
            ],
            [
              "unwinds",
              `${view.unwinds_requested} requested · ${view.unwinds_flattened} flat`,
            ],
            ["failures", String(view.failures)],
          ]}
        />
      </Group>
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
          <Pill
            tone={
              view.recovered
                ? "good"
                : view.recovery_failed === null
                  ? "busy"
                  : "bad"
            }
          >
            {view.recovered
              ? "replayed"
              : view.recovery_failed === null
                ? "not replayed"
                : "unreplayable"}
          </Pill>
        </>
      }
    >
      {view.recovery_failed === null ? null : (
        <p className="error">
          the execution journal for {view.day ?? "today"} will not replay:{" "}
          {view.recovery_failed}
        </p>
      )}
      {view.torn_tail === null ? null : (
        <p className="muted">
          a torn tail was cut when the journal opened ({view.discarded_bytes}{" "}
          bytes): {view.torn_tail}
        </p>
      )}
      <Ledger view={view} />
      <Held
        label="Unresolved exposure"
        rows={view.unresolved}
        total={view.unresolved_boxes}
      />
      <Residual rows={view.residual} />
      <Held label="Open" rows={view.open} total={view.open_boxes} closable />
      <FundsGroup funds={view.funds} />
      <BrokerUpdates view={view} />
      <Refusals view={view} />
    </Panel>
  );
});
