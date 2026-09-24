import { Fragment, useState, type ReactNode } from "react";
import { Panel } from "../../components/Panel";
import { Pill, type Tone } from "../../components/Pill";
import { formatClock, formatMillis } from "../../components/Value";
import type { TradeCycle } from "../../types/api";
import { CycleDetail } from "./CycleDetail";
import { failure, group, heldMs } from "./tally";

const TONES: Record<string, Tone> = {
  establishing: "busy",
  open: "busy",
  closing: "busy",
  closed: "good",
  aborted: "off",
  unwinding: "warn",
  unwound: "reset",
  needs_intervention: "bad",
};

interface Column {
  heading: string;
  numeric?: boolean;
  cell: (cycle: TradeCycle) => ReactNode;
}

function StatePill({ cycle }: { cycle: TradeCycle }) {
  return <Pill tone={TONES[cycle.state] ?? "neutral"}>{cycle.state}</Pill>;
}

function Box({ cycle }: { cycle: TradeCycle }) {
  return (
    <>
      {cycle.symbol} {cycle.lower_strike}/{cycle.upper_strike}
      <div className="muted">
        {cycle.direction} · {cycle.expiry} · {cycle.quantity_units} units
      </div>
    </>
  );
}

const clock = (atMs: number | null): string => (atMs === null ? "—" : formatClock(atMs));

function Row({ cycle, columns }: { cycle: TradeCycle; columns: Column[] }) {
  const [open, setOpen] = useState(false);
  return (
    <Fragment>
      <tr>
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
          <td key={column.heading} className={column.numeric ? "n" : undefined}>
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
}: {
  title: string;
  tone: "telemetry" | "ledger" | "control";
  empty: string;
  cycles: TradeCycle[];
  columns: Column[];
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
        <table className="limits">
          <thead>
            <tr>
              <th />
              {columns.map((column) => (
                <th key={column.heading} className={column.numeric ? "n" : undefined}>
                  {column.heading}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {cycles.map((cycle) => (
              <Row key={cycle.intent} cycle={cycle} columns={columns} />
            ))}
          </tbody>
        </table>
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
  { heading: "expected net", numeric: true, cell: (cycle) => cycle.expected_net },
  { heading: "established", cell: (cycle) => clock(cycle.established_at_ms) },
];

const COMPLETED_COLUMNS: Column[] = [
  { heading: "box", cell: (cycle) => <Box cycle={cycle} /> },
  { heading: "margin used", numeric: true, cell: (cycle) => cycle.margin },
  { heading: "entry fees", numeric: true, cell: (cycle) => cycle.entry_charges ?? "—" },
  { heading: "exit fees", numeric: true, cell: (cycle) => cycle.exit_charges ?? "—" },
  { heading: "gross edge", numeric: true, cell: (cycle) => cycle.gross_edge },
  { heading: "net profit", numeric: true, cell: (cycle) => cycle.realised_net ?? "not realised" },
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
  { heading: "realised", numeric: true, cell: (cycle) => cycle.realised_net ?? "not realised" },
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
    />
  );
}
