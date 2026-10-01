import type { ReactNode } from "react";
import { Facts } from "../../components/Panel";
import { ScrollTable } from "../../components/ScrollTable";
import { formatInstant, formatInteger } from "../../components/Value";
import { useEngine } from "../../stores/engine";
import type { WatcherView } from "../../types/api";
import { BudgetLedger } from "../panels/BudgetLedger";

type Row = [string, string];

export function Card({
  title,
  rows,
  children,
}: {
  title: string;
  rows: Row[];
  children?: ReactNode;
}) {
  return (
    <section className="eval-card" aria-label={title}>
      <h3>{title}</h3>
      {rows.length === 0 ? null : <Facts tight rows={rows} />}
      {children}
    </section>
  );
}

export function whenAny(rows: [string, number][]): Row[] {
  return rows
    .filter(([, count]) => count > 0)
    .map(([label, count]): Row => [label, formatInteger(count)]);
}

export function StageOne({ watcher }: { watcher: WatcherView }) {
  const depth = watcher.authorising_arm === "depth_aware";
  const unpriced = watcher.touch_unpriced + watcher.depth_unpriced > 0;
  const arms = [
    {
      name: "touch",
      authorising: !depth,
      evaluated: watcher.touch_evaluated,
      qualified: watcher.touch_qualified,
      unpriced: watcher.touch_unpriced,
      best: watcher.touch_best_net,
    },
    {
      name: "depth",
      authorising: depth,
      evaluated: watcher.depth_evaluated,
      qualified: watcher.depth_qualified,
      unpriced: watcher.depth_unpriced,
      best: watcher.depth_best_net,
    },
  ];
  return (
    <section className="eval-card" aria-label="Stage 1">
      <h3>Stage 1 · this pass</h3>
      <ScrollTable className="eval-arms" rows={arms.length}>
        <thead>
          <tr>
            <th>arm</th>
            <th className="n">priced</th>
            <th className="n">pass</th>
            {unpriced ? <th className="n">unpriced</th> : null}
            <th className="n">best net</th>
          </tr>
        </thead>
        <tbody>
          {arms.map((arm) => (
            <tr key={arm.name} data-near={arm.authorising}>
              <td>{arm.authorising ? `${arm.name} · authorising` : arm.name}</td>
              <td className="n">{formatInteger(arm.evaluated)}</td>
              <td className="n">{formatInteger(arm.qualified)}</td>
              {unpriced ? <td className="n">{formatInteger(arm.unpriced)}</td> : null}
              <td className="n">{arm.best ?? "—"}</td>
            </tr>
          ))}
        </tbody>
      </ScrollTable>
      <p className="muted eval-note" aria-label="depth pad metric">
        {`strikes the ${watcher.depth_pad_percent}% pad left too thin for the size in the latest pass: ${watcher.depth_thinned}`}
      </p>
    </section>
  );
}

export function StageTwo({ watcher }: { watcher: WatcherView }) {
  return (
    <Card
      title="Stage 2 · 20 levels"
      rows={[
        ["passed", formatInteger(watcher.deep_passed)],
        ["awaiting books", formatInteger(watcher.deep_awaiting)],
        ["short", formatInteger(watcher.deep_short)],
        ["promoted", formatInteger(watcher.promotions_promoted)],
        ["promotion waiting", formatInteger(watcher.promotions_waiting)],
        ["refused at promotion", formatInteger(watcher.promotions_refused)],
      ]}
    />
  );
}

function MarginGap() {
  const gap = useEngine((store) => store.snapshot?.execution.margin_gap ?? null);
  return (
    <p className="muted eval-note" aria-label="margin gap metric">
      {gap === null || gap.samples === 0
        ? "exact margin against Margin Sense: no entry measured yet"
        : `exact margin against Margin Sense: median ${gap.p50 ?? "+0.00%"} · 90th ${
            gap.p90 ?? "+0.00%"
          } · ${gap.samples} entries`}
    </p>
  );
}

export function Admission({ watcher }: { watcher: WatcherView }) {
  return (
    <Card
      title="Admission"
      rows={[
        ["admitted", formatInteger(watcher.admitted)],
        ["over headroom", formatInteger(watcher.insufficient_headroom)],
        ["held by exact margin", formatInteger(watcher.exact_above_headroom)],
        ...whenAny([
          ["margin unknown, blocks", watcher.margin_unknown],
          ["margin pending", watcher.margin_pending],
        ]),
        [
          "margins unmeasured",
          `${formatInteger(watcher.margin_unmeasured)} of ${formatInteger(watcher.margin_keys)}`,
        ],
        [
          "oldest margin",
          watcher.margin_oldest_ms === null ? "—" : formatInstant(watcher.margin_oldest_ms),
        ],
      ]}
    >
      <MarginGap />
    </Card>
  );
}

export function realisedCounted(watcher: WatcherView): string {
  if (watcher.budget_realised_gains === null || watcher.budget_realised_losses === null) {
    return "unknown: today's ledger overflowed";
  }
  return `+${watcher.budget_realised_gains} / -${watcher.budget_realised_losses}`;
}

export function Budget({ watcher }: { watcher: WatcherView }) {
  return (
    <Card
      title="Budget"
      rows={[
        ["authoritative", watcher.authoritative_budget ?? "none"],
        ["effective", watcher.effective_budget],
        ["base", watcher.base_budget],
        ["realised counted", realisedCounted(watcher)],
        ["committed", watcher.committed_margin ?? "nothing held"],
        ["reserved this pass", watcher.reserved_this_pass],
      ]}
    >
      <BudgetLedger />
    </Card>
  );
}

export function InFlight({ watcher }: { watcher: WatcherView }) {
  return (
    <Card
      title="In flight"
      rows={[
        ["entries", formatInteger(watcher.in_flight_entries)],
        ["margin they hold", watcher.in_flight_margin ?? "unreadable, so none admitted"],
        ["exits", formatInteger(watcher.in_flight_exits)],
        ["unwinds", formatInteger(watcher.in_flight_unwinds)],
        ...whenAny([
          ["held: already sent", watcher.duplicate_in_flight],
          ["held: underlying has a box", watcher.duplicate_underlying_held],
          ["held: strike pair taken", watcher.duplicate_pair_taken],
          ["held: quote refuted", watcher.duplicate_refuted],
          ["exits held: already sent", watcher.exits_held],
          ["exits held: quote refuted", watcher.exits_refuted],
          ["dropped: queue full", watcher.commands_dropped],
        ]),
      ]}
    />
  );
}

export function DayClose({ watcher }: { watcher: WatcherView }) {
  return (
    <Card
      title="The day's close"
      rows={[
        ["expiring today", formatInteger(watcher.expiring_open)],
        ["held overnight", formatInteger(watcher.held_overnight)],
        ["passes after entry stop", formatInteger(watcher.entries_after_entry_stop)],
      ]}
    />
  );
}
