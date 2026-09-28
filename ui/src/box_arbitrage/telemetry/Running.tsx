import { Facts } from "../../components/Panel";
import { ModeSplit } from "../../components/Mode";
import { formatMillis } from "../../components/Value";
import { useEngine, useFeedStale } from "../../stores/engine";
import { paiseOf, rupeesFrom } from "../panels/BudgetLedger";
import { pnlClass } from "./Cycles";

const UNFIT = "does not fit the money type";
const NOT_PRICED = "not priced: an open box has no live book";

export function runningRows(
  realised: string | null,
  unrealised: string | null,
): [string, string][] {
  const settled = paiseOf(realised);
  const open = paiseOf(unrealised);
  return [
    ["realised today", realised ?? UNFIT],
    ["unrealised now", unrealised ?? NOT_PRICED],
    [
      "total",
      settled === null || open === null ? NOT_PRICED : rupeesFrom(settled + open),
    ],
  ];
}

export function staleNote(stale: boolean, ageMs: number | null): string | null {
  if (!stale) {
    return null;
  }
  return ageMs === null ? "stale: no frame yet" : `stale ${Math.round(ageMs / 1_000)}s`;
}

export function RunningTotals() {
  const paper = useEngine((store) => store.snapshot?.execution.paper.realised_net ?? null);
  const live = useEngine((store) => store.snapshot?.execution.live.realised_net ?? null);
  const unrealised = useEngine((store) => store.snapshot?.watcher.marks.unrealised ?? null);
  const { stale, ageMs } = useFeedStale();
  const note = staleNote(stale, ageMs);

  if (unrealised === null) {
    return <p className="muted">waiting for the engine</p>;
  }
  const realised = { paper, live };
  return (
    <div className={stale ? "live-figures live-figures--stale" : "live-figures"}>
      <ModeSplit
        render={(mode) => (
          <Facts
            tight
            rows={runningRows(realised[mode], unrealised[mode]).map(([label, value]) => [
              label,
              <span className={pnlClass(value)}>{value}</span>,
            ])}
          />
        )}
      />
      {note === null ? (
        <p className="muted">marked on the feed's touch, every watcher pass</p>
      ) : (
        <p className="muted">
          {note} · the marks below are the last the feed priced
          {ageMs === null ? "" : ` (${formatMillis(ageMs)} ago)`}
        </p>
      )}
    </div>
  );
}
