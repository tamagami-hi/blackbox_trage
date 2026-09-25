import type { ReactNode } from "react";
import { Facts, Group, Panel } from "../../components/Panel";
import { formatInstant } from "../../components/Value";
import type { MissedView, TradeDay } from "../../types/api";
import { percent, tally } from "./tally";
import { BudgetLedger } from "../BudgetLedger";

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
        <div className="box-table-wrap">
          <table className="box-table">
            <thead>
              <tr>
                <th>first seen</th>
                <th>box</th>
                <th className="num">touch net</th>
                <th className="num">depth net</th>
              </tr>
            </thead>
            <tbody>
              {missed.recent.map((row) => (
                <tr key={row.box_id}>
                  <td>{formatInstant(row.first_seen_ms)}</td>
                  <td>{row.box_id}</td>
                  <td className="num">{row.touch_net}</td>
                  <td className="num">{row.depth_net ?? "cannot fill"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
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
  const counts = tally(read.cycles);
  return (
    <Panel title="Counts and rates" span={6} tone="control" aside={aside}>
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
      <Group label="Where the trades came from">
        {counts.underlyings.length === 0 ? (
          <p className="muted">no box reached the executioner on this day</p>
        ) : (
          <div className="box-table-wrap">
            <table className="box-table">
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
              </table>
          </div>
        )}
      </Group>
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

export function ProfitAndLoss({ read }: { read: TradeDay }) {
  const live = read.cycles.some((cycle) => cycle.mode === "live");
  const allTime = read.all_time;
  return (
    <Panel title="Profit and loss" span={6} tone="ledger">
      <Group label={`Realised on ${read.day}`}>
        <Facts
          tight
          rows={[
            ["gains", read.realised.gains],
            ["losses", read.realised.losses],
            ["net", read.realised.net],
          ]}
        />
      </Group>
      <Group label="Authoritative margin, now">
        <BudgetLedger />
      </Group>
      <Group label="Realised, all time">
        {allTime.realised === null ? (
          <p className="error">the totals across days do not fit the money type</p>
        ) : (
          <Facts
            tight
            rows={[
              ["gains", allTime.realised.gains],
              ["losses", allTime.realised.losses],
              ["net", allTime.realised.net],
              [
                "across",
                allTime.first_day === null
                  ? "no journal day yet"
                  : `${allTime.days} journal ${allTime.days === 1 ? "day" : "days"} since ${allTime.first_day}`,
              ],
              ["boxes", `${allTime.boxes} sent · ${allTime.established} established · ${allTime.settled} settled`],
              ["failed", `${allTime.aborted} aborted flat · ${allTime.unwound} unwound`],
            ]}
          />
        )}
        {allTime.unreadable.map((damage) => (
          <p key={damage} className="error">
            not counted: {damage}
          </p>
        ))}
        <p className="muted">
          Read from every execution journal, which is never deleted. A box carried across days
          counts once, on the day it settled.
        </p>
      </Group>
      <Group label="Realised, per day">
        {allTime.by_day.length === 0 ? (
          <p className="muted">no journal day yet</p>
        ) : (
          <div className="box-table-wrap">
            <table className="box-table">
                <thead>
                  <tr>
                    <th>day</th>
                    <th className="num">settled</th>
                    <th className="num">failed</th>
                    <th className="num">gains</th>
                    <th className="num">losses</th>
                    <th className="num">net</th>
                  </tr>
                </thead>
                <tbody>
                  {allTime.by_day.map((row) => (
                    <tr key={row.day}>
                      <td>{row.day}</td>
                      <td className="num">{row.settled}</td>
                      <td className="num">{row.aborted + row.unwound}</td>
                      <td className="num">{row.realised.gains}</td>
                      <td className="num">{row.realised.losses}</td>
                      <td className="num">{row.realised.net}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
          </div>
        )}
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
