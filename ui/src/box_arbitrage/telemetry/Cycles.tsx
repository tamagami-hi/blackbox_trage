import { Fragment, useState, type ReactNode } from "react";
import { Panel } from "../../components/Panel";
import { formatClock, formatMillis } from "../../components/Value";
import type { TradeCycle } from "../../types/api";
import { CycleDetail } from "./CycleDetail";
import { failure, group, heldMs } from "./tally";
import { ModeBadge, modeOf } from "../../components/Mode";
import { newestFirst } from "./newest";

function latestActivity(cycle: TradeCycle): number {
  return cycle.closed_at_ms ?? cycle.established_at_ms ?? cycle.opened_at_ms;
}

interface Column {
  heading: string;
  numeric?: boolean;
  cell: (cycle: TradeCycle) => ReactNode;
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
}: {
  cycle: TradeCycle;
  columns: Column[];
  marker: string;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Fragment>
      <tr className={marker}>
        <td>
          <button
            type="button"
            aria-expanded={open}
            aria-label={`details for ${cycle.intent}`}
            onClick={() => setOpen(!open)}
          >
            {open ? "hide" : "show"}
          </button>
        </td>
        {columns.map((column) => (
          <td key={column.heading} className={column.numeric ? "num" : undefined}>
            {column.cell(cycle)}
          </td>
        ))}
      </tr>
      {open ? (
        <tr>
          <td colSpan={columns.length + 1}>
            <CycleDetail cycle={cycle} />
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
}: {
  title: string;
  tone: "telemetry" | "ledger" | "control";
  empty: string;
  cycles: TradeCycle[];
  columns: Column[];
  marker?: string;
}) {
  return (
    <Panel
      title={title}
      span={12}
      tone={tone}
      aside={<span className="muted">{cycles.length}</span>}
    >
      {cycles.length === 0 ? (
        <p className="muted">{empty}</p>
      ) : (
        <div className="box-table-wrap">
          <table className="box-table">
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
                <Row key={cycle.intent} cycle={cycle} columns={columns} marker={marker} />
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Panel>
  );
}

const OPEN_COLUMNS: Column[] = [
  { heading: "opened", cell: (cycle) => clock(cycle.opened_at_ms) },
  { heading: "box", cell: (cycle) => <Box cycle={cycle} /> },
  { heading: "state", cell: (cycle) => <StatePill cycle={cycle} /> },
  { heading: "margin", numeric: true, cell: (cycle) => cycle.margin },
  { heading: "gross edge", numeric: true, cell: (cycle) => cycle.gross_edge },
  {
    heading: "expected net",
    numeric: true,
    cell: (cycle) => <Net value={cycle.expected_net} empty="—" />,
  },
  { heading: "established", cell: (cycle) => clock(cycle.established_at_ms) },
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
  return (
    <CycleTable
      title="Open trades"
      tone="telemetry"
      empty="nothing is open"
      cycles={cycles.filter((cycle) => group(cycle) === "open")}
      columns={OPEN_COLUMNS}
      marker="box-row--open"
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
