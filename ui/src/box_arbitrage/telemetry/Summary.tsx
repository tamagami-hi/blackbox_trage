import { Fragment } from "react";
import type { ReactNode } from "react";
import { Facts, Group, Panel } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import { MODES, ModeBadge, ModeSplit, modeOf } from "../../components/Mode";
import type { DayLedger, MissedView, ModeTotals, Realised, TradeDay } from "../../types/api";
import { percent, tally } from "./tally";
import { BudgetLedger } from "../panels/BudgetLedger";
import { RunningTotals } from "./Running";
import { newestFirst } from "./newest";
import { ScrollTable } from "../../components/ScrollTable";

function Missed({ missed, today }: { missed: MissedView; today: boolean }) {
  if (!today) {
    return (
      <p className="muted">
        Missed boxes are counted live and are not journaled, so a past day has none to show.
      </p>
    );
  }
  return (
    <>
      <Facts
        tight
        rows={[["distinct boxes today", String(missed.distinct)]]}
      />
      {missed.recent.length === 0 ? null : (
          <ScrollTable className="box-table" rows={missed.recent.length} order="newest first" framed>
            <thead>
              <tr>
                <th>first seen</th>
                <th>box</th>
                <th className="num">touch net</th>
                <th className="num">depth net</th>
              </tr>
            </thead>
            <tbody>
              {newestFirst(missed.recent, (row) => row.first_seen_ms).map((row) => (
                <tr key={row.box_id}>
                  <td>{formatInstant(row.first_seen_ms)}</td>
                  <td>{row.box_id}</td>
                  <td className="num">{row.touch_net}</td>
                  <td className="num">{row.depth_net ?? "cannot fill"}</td>
                </tr>
              ))}
            </tbody>
          </ScrollTable>
      )}
    </>
  );
}

function ModeCounts({ cycles }: { cycles: TradeDay["cycles"] }) {
  const counts = tally(cycles);
  return (
    <>
      <Facts
        tight
        rows={[
          ["entries sent", String(counts.entries)],
          ["established", String(counts.established)],
          ["settled", String(counts.settled)],
          ["still open", String(counts.open)],
          ["failed to execute (flat)", String(counts.failedToExecute)],
          ["partial entries", String(counts.partialEntries)],
          ["partial exits", String(counts.partialExits)],
          ["unwound flat", String(counts.unwound)],
          ["cancelled legs", String(counts.cancelledLegs)],
          ["success rate (established ÷ sent)", percent(counts.successRate)],
          ["completion rate (settled ÷ established)", percent(counts.completionRate)],
        ]}
      />
      {counts.underlyings.length === 0 ? (
        <p className="muted">no box reached the executioner in this mode</p>
      ) : (
          <ScrollTable className="box-table" rows={counts.underlyings.length} framed>
            <thead>
              <tr>
                <th>underlying</th>
                <th className="num">sent</th>
                <th className="num">settled</th>
              </tr>
            </thead>
            <tbody>
              {counts.underlyings.map((row) => (
                <tr key={row.symbol}>
                  <td>{row.symbol}</td>
                  <td className="num">{row.entries}</td>
                  <td className="num">{row.settled}</td>
                </tr>
              ))}
            </tbody>
          </ScrollTable>
      )}
    </>
  );
}

export function CountsAndRates({
  read,
  missed,
  today,
  aside,
  collected,
}: {
  read: TradeDay;
  missed: MissedView;
  today: boolean;
  aside: ReactNode;
  collected: [string, string][];
}) {
  return (
    <Panel title="Counts and rates" span={6} tone="control" aside={aside}>
      <ModeSplit
        render={(mode) => (
          <ModeCounts cycles={read.cycles.filter((cycle) => modeOf(cycle.mode) === mode)} />
        )}
      />
      <Group label="Missed with quantity awareness">
        <p className="muted">
          Boxes the touch arm qualified that the depth arm rejected, because level one to five
          could not fill the lot at a price that clears the gate.
        </p>
        <Missed missed={missed} today={today} />
      </Group>
      <Group label="Collector">
        <Facts tight rows={collected} />
      </Group>
    </Panel>
  );
}

function realisedRows(realised: Realised): [string, string][] {
  return [
    ["gains", realised.gains],
    ["losses", realised.losses],
    ["net", realised.net],
  ];
}

function AllTimeTotals({ totals }: { totals: ModeTotals }) {
  if (totals.realised === null) {
    return <p className="error">the totals across days do not fit the money type</p>;
  }
  return (
    <Facts
      tight
      rows={[
        ...realisedRows(totals.realised),
        [
          "boxes",
          `${totals.boxes} sent · ${totals.established} established · ${totals.settled} settled`,
        ],
        ["failed", `${totals.aborted} aborted flat · ${totals.unwound} unwound`],
      ]}
    />
  );
}

function PerDay({ rows }: { rows: DayLedger[] }) {
  if (rows.length === 0) {
    return <p className="muted">no journal day yet</p>;
  }
  return (
      <ScrollTable className="box-table" rows={rows.length} framed>
        <thead>
          <tr>
            <th rowSpan={2}>day</th>
            {MODES.map((mode) => (
              <th key={mode} colSpan={3} className="num">
                <ModeBadge mode={mode} short />
              </th>
            ))}
          </tr>
          <tr>
            {MODES.map((mode) => (
              <Fragment key={mode}>
                <th className="num">settled</th>
                <th className="num">failed</th>
                <th className="num">net</th>
              </Fragment>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.day}>
              <td>{row.day}</td>
              {MODES.map((mode) => (
                <Fragment key={mode}>
                  <td className="num">{row[mode].settled}</td>
                  <td className="num">{row[mode].aborted + row[mode].unwound}</td>
                  <td className={`num mode-cell--${mode}`}>{row[mode].realised.net}</td>
                </Fragment>
              ))}
            </tr>
          ))}
        </tbody>
      </ScrollTable>
  );
}

export function ProfitAndLoss({ read }: { read: TradeDay }) {
  const live = read.cycles.some((cycle) => cycle.mode === "live");
  const allTime = read.all_time;
  return (
    <Panel title="Profit and loss" span={6} tone="ledger">
      <Group label="Running today: realised, unrealised and their sum">
        <RunningTotals />
      </Group>
      <Group label={`Realised on ${read.day}`}>
        <ModeSplit render={(mode) => <Facts tight rows={realisedRows(read.realised[mode])} />} />
      </Group>
      <Group label="Authoritative margin, now">
        <BudgetLedger />
      </Group>
      <Group label="Realised, all time">
        <ModeSplit render={(mode) => <AllTimeTotals totals={allTime[mode]} />} />
        <Facts
          tight
          rows={[
            [
              "across",
              allTime.first_day === null
                ? "no journal day yet"
                : `${allTime.days} journal ${allTime.days === 1 ? "day" : "days"} since ${allTime.first_day}`,
            ],
          ]}
        />
        {allTime.unreadable.map((damage) => (
          <p key={damage} className="error">
            not counted: {damage}
          </p>
        ))}
        <p className="muted">
          Read from every execution journal, which is never deleted. A box carried across days
          counts once, on the day it settled. Paper and live are never added together.
        </p>
      </Group>
      <Group label="Realised, per day">
        <PerDay rows={allTime.by_day} />
      </Group>
      <Group label="Box versus broker">
        <p className="muted">
          {live
            ? "not built: the delta needs live fills and a reconciled reference"
            : "paper: there are no broker fills to compare against"}
        </p>
      </Group>
    </Panel>
  );
}
