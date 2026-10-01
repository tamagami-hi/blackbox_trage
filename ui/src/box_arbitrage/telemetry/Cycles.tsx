import { Fragment, useState, type ReactNode } from "react";
import { Panel } from "../../components/Panel";
import { formatClock, formatMillis } from "../../components/Value";
import type { BoxMarkView, TradeCycle } from "../../types/api";
import { CycleDetail } from "./CycleDetail";
import { failure, group, heldMs } from "./tally";
import { ModeBadge, modeOf } from "../../components/Mode";
import { newestFirst } from "./newest";
import { useEngine, useFeedStale } from "../../stores/engine";
import { staleNote } from "./Running";
import { ExitNow } from "./ExitNow";
import { ScrollTable, TELEMETRY_ROWS } from "../../components/ScrollTable";

function latestActivity(cycle: TradeCycle): number {
  return cycle.closed_at_ms ?? cycle.established_at_ms ?? cycle.opened_at_ms;
}

interface Live {
  marks: BoxMarkView[];
  stale: boolean;
  ageMs: number | null;
}

interface Column {
  heading: string;
  numeric?: boolean;
  cell: (cycle: TradeCycle, live: Live) => ReactNode;
}

const NO_LIVE: Live = { marks: [], stale: false, ageMs: null };

function markOf(live: Live, intent: string): BoxMarkView | null {
  return live.marks.find((mark) => mark.intent === intent) ?? null;
}

function LiveCell({
  live,
  cycle,
  render,
}: {
  live: Live;
  cycle: TradeCycle;
  render: (mark: BoxMarkView) => ReactNode;
}) {
  const mark = markOf(live, cycle.intent);
  if (mark === null) {
    return <span className="live-unpriced">P&amp;L when flat</span>;
  }
  if (mark.unpriced_reason !== null) {
    return <span className="live-unpriced">{mark.unpriced_reason}</span>;
  }
  return (
    <span className={live.stale ? "live-cell--stale" : undefined}>
      {render(mark)}
      {live.stale ? (
        <span className="live-gap">{staleNote(live.stale, live.ageMs)}</span>
      ) : null}
    </span>
  );
}

function StatePill({ cycle }: { cycle: TradeCycle }) {
  return (
    <span className={`box-status box-status--${cycle.state}`}>
      {cycle.state.replace(/_/g, " ")}
    </span>
  );
}

export function pnlClass(value: string | null): string {
  if (value === null) {
    return "";
  }
  const amount = Number(value);
  if (!Number.isFinite(amount) || amount === 0) {
    return "";
  }
  return amount > 0 ? "pnl-pos" : "pnl-neg";
}

function Net({ value, empty }: { value: string | null; empty: string }) {
  return <span className={`box-net ${pnlClass(value)}`}>{value ?? empty}</span>;
}

function Box({ cycle }: { cycle: TradeCycle }) {
  return (
    <>
      <span className="box-sym">{cycle.symbol}</span>
      {cycle.lower_strike}/{cycle.upper_strike}
      <div className="box-dim">
        <ModeBadge mode={modeOf(cycle.mode)} short /> {cycle.direction} · {cycle.expiry} ·{" "}
        {cycle.quantity_units} units
      </div>
    </>
  );
}

const clock = (atMs: number | null): string => (atMs === null ? "—" : formatClock(atMs));

function Row({
  cycle,
  columns,
  marker,
  live,
  open,
  onToggle,
}: {
  cycle: TradeCycle;
  columns: Column[];
  marker: string;
  live: Live;
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <Fragment>
      <tr className={marker}>
        <td>
          <button
            type="button"
            aria-expanded={open}
            aria-label={`details for ${cycle.intent}`}
            onClick={onToggle}
          >
            {open ? "hide" : "show"}
          </button>
        </td>
        {columns.map((column) => (
          <td key={column.heading} className={column.numeric ? "num" : undefined}>
            {column.cell(cycle, live)}
          </td>
        ))}
      </tr>
      {open ? (
        <tr>
          <td colSpan={columns.length + 1}>
            <CycleDetail cycle={cycle} mark={markOf(live, cycle.intent)} />
          </td>
        </tr>
      ) : null}
    </Fragment>
  );
}

function CycleTable({
  title,
  tone,
  empty,
  cycles,
  columns,
  marker = "",
  live = NO_LIVE,
  aside,
}: {
  title: string;
  tone: "telemetry" | "ledger" | "control";
  empty: string;
  cycles: TradeCycle[];
  columns: Column[];
  marker?: string;
  live?: Live;
  aside?: ReactNode;
}) {
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  const toggle = (intent: string) =>
    setOpened((held) => {
      const next = new Set(held);
      if (!next.delete(intent)) {
        next.add(intent);
      }
      return next;
    });
  return (
    <Panel
      title={title}
      span={12}
      tone={tone}
      aside={
        <span className="muted">
          {cycles.length}
          {aside}
        </span>
      }
    >
      {cycles.length === 0 ? (
        <p className="muted">{empty}</p>
      ) : (
          <ScrollTable
            className="box-table"
            rows={cycles.length}
            order="newest first"
            framed
            visibleRows={TELEMETRY_ROWS}
            grown={opened.size > 0}
          >
            <thead>
              <tr>
                <th />
                {columns.map((column) => (
                  <th key={column.heading} className={column.numeric ? "num" : undefined}>
                    {column.heading}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {newestFirst(cycles, latestActivity).map((cycle) => (
                <Row
                  key={cycle.intent}
                  cycle={cycle}
                  columns={columns}
                  marker={marker}
                  live={live}
                  open={opened.has(cycle.intent)}
                  onToggle={() => toggle(cycle.intent)}
                />
              ))}
            </tbody>
          </ScrollTable>
      )}
    </Panel>
  );
}

const OPEN_COLUMNS: Column[] = [
  { heading: "opened", cell: (cycle) => clock(cycle.opened_at_ms) },
  { heading: "box", cell: (cycle) => <Box cycle={cycle} /> },
  { heading: "state", cell: (cycle) => <StatePill cycle={cycle} /> },
  { heading: "margin", numeric: true, cell: (cycle) => cycle.margin },
  {
    heading: "expected net",
    numeric: true,
    cell: (cycle) => <Net value={cycle.expected_net} empty="—" />,
  },
  {
    heading: "live P&L",
    numeric: true,
    cell: (cycle, live) => (
      <LiveCell
        live={live}
        cycle={cycle}
        render={(mark) => (
          <>
            <span className={`box-net ${pnlClass(mark.net_pnl)}`}>{mark.net_pnl}</span>
            <span className="live-gap">realisable {mark.realisable_net}</span>
          </>
        )}
      />
    ),
  },
  {
    heading: "to target",
    numeric: true,
    cell: (cycle, live) => (
      <LiveCell
        live={live}
        cycle={cycle}
        render={(mark) => (
          <>
            {mark.gap_to_target}
            <span className="live-gap">edge left {mark.remaining_edge}</span>
          </>
        )}
      />
    ),
  },
  {
    heading: "held",
    cell: (cycle, live) => (
      <LiveCell
        live={live}
        cycle={cycle}
        render={(mark) => (
          <>
            {formatMillis(mark.held_ms)}
            <span className="live-gap">
              {mark.book} {mark.book_age_ms === null ? "age unknown" : `${mark.book_age_ms} ms`}
            </span>
          </>
        )}
      />
    ),
  },
  {
    heading: "",
    numeric: true,
    cell: (cycle, live) => {
      const mark = markOf(live, cycle.intent);
      return (
        <ExitNow
          intent={cycle.intent}
          mode={cycle.mode}
          pnl={mark?.net_pnl ?? null}
          open={mark !== null}
        />
      );
    },
  },
];

const COMPLETED_COLUMNS: Column[] = [
  { heading: "box", cell: (cycle) => <Box cycle={cycle} /> },
  { heading: "margin used", numeric: true, cell: (cycle) => cycle.margin },
  { heading: "entry fees", numeric: true, cell: (cycle) => cycle.entry_charges ?? "—" },
  { heading: "exit fees", numeric: true, cell: (cycle) => cycle.exit_charges ?? "—" },
  { heading: "gross edge", numeric: true, cell: (cycle) => cycle.gross_edge },
  {
    heading: "net profit",
    numeric: true,
    cell: (cycle) => <Net value={cycle.realised_net} empty="not realised" />,
  },
  {
    heading: "held",
    cell: (cycle) => {
      const held = heldMs(cycle);
      return held === null ? "—" : formatMillis(held);
    },
  },
  { heading: "exit condition", cell: (cycle) => cycle.exit_reason ?? "—" },
  { heading: "closed", cell: (cycle) => clock(cycle.closed_at_ms) },
];

const FAILED_COLUMNS: Column[] = [
  { heading: "opened", cell: (cycle) => clock(cycle.opened_at_ms) },
  { heading: "box", cell: (cycle) => <Box cycle={cycle} /> },
  { heading: "what happened", cell: (cycle) => failure(cycle) ?? "—" },
  { heading: "state", cell: (cycle) => <StatePill cycle={cycle} /> },
  { heading: "entry fees", numeric: true, cell: (cycle) => cycle.entry_charges ?? "—" },
  { heading: "closing fees", numeric: true, cell: (cycle) => cycle.exit_charges ?? "—" },
  {
    heading: "realised",
    numeric: true,
    cell: (cycle) => <Net value={cycle.realised_net} empty="not realised" />,
  },
  { heading: "reason", cell: (cycle) => cycle.detail ?? "—" },
];

export function OpenTrades({ cycles }: { cycles: TradeCycle[] }) {
  const marks = useEngine((store) => store.snapshot?.watcher.marks.rows ?? null);
  const { stale, ageMs } = useFeedStale();
  const live: Live = { marks: marks ?? [], stale, ageMs };
  return (
    <CycleTable
      title="Open trades"
      tone="telemetry"
      empty="nothing is open"
      cycles={cycles.filter((cycle) => group(cycle) === "open")}
      columns={OPEN_COLUMNS}
      marker="box-row--open"
      live={live}
      aside={marks === null ? null : ` · ${marks.length} marked this pass`}
    />
  );
}

export function CompletedTrades({ cycles }: { cycles: TradeCycle[] }) {
  return (
    <CycleTable
      title="Completed trades"
      tone="ledger"
      empty="no box settled on this day"
      cycles={cycles.filter((cycle) => group(cycle) === "completed")}
      columns={COMPLETED_COLUMNS}
    />
  );
}

export function FailedTrades({ cycles }: { cycles: TradeCycle[] }) {
  return (
    <CycleTable
      title="Failed trades"
      tone="control"
      empty="nothing failed, partly filled or was cancelled on this day"
      cycles={cycles.filter((cycle) => group(cycle) === "failed")}
      columns={FAILED_COLUMNS}
      marker="box-row--failed"
    />
  );
}
