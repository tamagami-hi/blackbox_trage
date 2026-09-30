import { memo } from "react";
import { Facts, Group, Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { formatInstant } from "../../components/Value";
import { useEngine } from "../../stores/engine";
import type { ExitSignalView, ProposalView, WatcherView } from "../../types/api";
import { largestFirst } from "../telemetry/newest";
import { paiseOf } from "../panels/BudgetLedger";
import { ScrollTable } from "../../components/ScrollTable";
import { QuoteAgreement } from "./QuoteAgreement";

const RUN_TONE = {
  running: "good",
  draining: "warn",
  stopped: "off",
} as const;

function Counts({ watcher }: { watcher: WatcherView }) {
  const depth = watcher.authorising_arm === "depth_aware";
  return (
    <Group label="This pass">
      <ScrollTable className="limits" rows={2}>
        <thead>
          <tr>
            <th>arm</th>
            <th className="n">evaluated</th>
            <th className="n">qualified</th>
            <th className="n">unpriced</th>
            <th className="n">best net</th>
          </tr>
        </thead>
        <tbody>
          <tr data-near={!depth}>
            <td>touch{depth ? "" : " · authorising"}</td>
            <td className="n">{watcher.touch_evaluated}</td>
            <td className="n">{watcher.touch_qualified}</td>
            <td className="n">{watcher.touch_unpriced}</td>
            <td className="n">{watcher.touch_best_net ?? "—"}</td>
          </tr>
          <tr data-near={depth}>
            <td>depth{depth ? " · authorising" : ""}</td>
            <td className="n">{watcher.depth_evaluated}</td>
            <td className="n">{watcher.depth_qualified}</td>
            <td className="n">{watcher.depth_unpriced}</td>
            <td className="n">{watcher.depth_best_net ?? "—"}</td>
          </tr>
        </tbody>
      </ScrollTable>
      <p className="muted">
        Both arms are priced every pass. The switch selects which one may
        authorise an entry, not which one is computed.
      </p>
    </Group>
  );
}

function Admission({ watcher }: { watcher: WatcherView }) {
  return (
    <Group label="Admission">
      <Facts
        tight
        rows={[
          ["admitted", String(watcher.admitted)],
          ["margin unknown", String(watcher.margin_unknown)],
          ["margin pending", String(watcher.margin_pending)],
          ["insufficient headroom", String(watcher.insufficient_headroom)],
          [
            "held: a measured exact margin over the headroom",
            String(watcher.exact_above_headroom),
          ],
          [
            "Margin Sense: boxes in the band not measured",
            `${watcher.margin_unmeasured} of ${watcher.margin_keys}`,
          ],
          [
            "Margin Sense: oldest measurement",
            watcher.margin_oldest_ms === null
              ? "nothing measured yet"
              : formatInstant(watcher.margin_oldest_ms),
          ],
          ["base budget", watcher.base_budget],
          ["effective budget", watcher.effective_budget],
          [
            "realised counted",
            watcher.budget_realised_gains === null || watcher.budget_realised_losses === null
              ? "unknown: earlier journal days could not be read"
              : `+${watcher.budget_realised_gains} / -${watcher.budget_realised_losses}${
                  watcher.budget_since_ms === null
                    ? ""
                    : ` since ${formatInstant(watcher.budget_since_ms)}`
                }`,
          ],
          ["authoritative budget", watcher.authoritative_budget ?? "none"],
          ["committed margin", watcher.committed_margin ?? "nothing held"],
          ["reserved this pass", watcher.reserved_this_pass],
        ]}
      />
      {watcher.margin_unknown > 0 ? (
        <p className="muted">
          An unknown margin blocks admission rather than being treated as zero.
        </p>
      ) : null}
    </Group>
  );
}

function DayClose({ watcher }: { watcher: WatcherView }) {
  return (
    <Group label="The day's close">
      <Facts
        tight
        rows={[
          ["open boxes expiring today", String(watcher.expiring_open)],
          ["boxes held for the next session", String(watcher.held_overnight)],
          [
            "passes with entries closed by the entry stop",
            String(watcher.entries_after_entry_stop),
          ],
        ]}
      />
      <p className="muted">
        A box expiring today is always closed; one held for the next session is the profile's
        carry-overnight setting at work, never past its expiry.
      </p>
    </Group>
  );
}

function InFlight({ watcher }: { watcher: WatcherView }) {
  return (
    <Group label="In flight">
      <Facts
        tight
        rows={[
          ["entries sent, not yet processed", String(watcher.in_flight_entries)],
          ["margin they hold", watcher.in_flight_margin ?? "unreadable, so no entry is admitted"],
          ["exits queued", String(watcher.in_flight_exits)],
          ["unwinds queued", String(watcher.in_flight_unwinds)],
          ["proposals held back as already sent", String(watcher.duplicate_in_flight)],
          [
            "proposals held back, underlying already holds a box",
            String(watcher.duplicate_underlying_held),
          ],
          [
            "boxes held back, their strike pair is open or in flight",
            String(watcher.duplicate_pair_taken),
          ],
          [
            "boxes held back, Dhan's quote refuted them and their book has not moved",
            String(watcher.duplicate_refuted),
          ],
          ["exit signals held back as already sent", String(watcher.exits_held)],
          [
            "exit signals held back, Dhan's quote refuted them and their book has not moved",
            String(watcher.exits_refuted),
          ],
          ["commands dropped on a full queue", String(watcher.commands_dropped)],
        ]}
      />
      <p className="muted">
        A box stays out of evaluation, and its margin stays spent, from the moment
        its command is sent until the executioner has processed it.
      </p>
    </Group>
  );
}

function Proposals({ rows }: { rows: ProposalView[] }) {
  if (rows.length === 0) {
    return (
      <Group label="Proposals">
        <p className="muted">nothing qualified on the last pass</p>
      </Group>
    );
  }
  return (
    <Group label="Proposals">
      <ScrollTable className="limits" rows={rows.length} order="largest expected net first">
        <thead>
          <tr>
            <th>box</th>
            <th className="n">qty</th>
            <th className="n">gross</th>
            <th className="n">expected net</th>
            <th className="n">margin</th>
          </tr>
        </thead>
        <tbody>
          {largestFirst(rows, (row) => paiseOf(row.expected_net)).map((row) => (
            <tr key={row.box_id}>
              <td>
                {row.box_id}
                <div className="muted">
                  {row.direction} · levels {row.levels_used.join("/") || "touch"} ·{" "}
                  {row.rate_card_version}
                </div>
              </td>
              <td className="n">{row.quantity}</td>
              <td className="n">{row.gross_edge}</td>
              <td className="n">{row.expected_net}</td>
              <td className="n">{row.margin_required}</td>
            </tr>
          ))}
        </tbody>
      </ScrollTable>
      <p className="muted">
        Expected net is after both slippage allowances, the safety buffer and
        estimated charges on entry and exit. It is not gross.
      </p>
    </Group>
  );
}

function Exits({ rows }: { rows: ExitSignalView[] }) {
  if (rows.length === 0) {
    return null;
  }
  return (
    <Group label="Exit signals">
      <ScrollTable className="limits" rows={rows.length} order="largest P&L first">
        <thead>
          <tr>
            <th>intent</th>
            <th>reason</th>
            <th className="n">net</th>
            <th className="n">realisable</th>
            <th className="n">edge left</th>
          </tr>
        </thead>
        <tbody>
          {largestFirst(rows, (row) => paiseOf(row.net_pnl)).map((row) => (
            <tr key={`${row.intent}-${row.reason}`}>
              <td>{row.intent}</td>
              <td>{row.reason}</td>
              <td className="n">{row.net_pnl}</td>
              <td className="n">{row.realisable_net}</td>
              <td className="n">{row.remaining_edge}</td>
            </tr>
          ))}
        </tbody>
      </ScrollTable>
    </Group>
  );
}

export const LiveEvaluation = memo(function LiveEvaluation() {
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);
  const quote = useEngine((store) => store.snapshot?.feed.depth.at_quote ?? null);
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );

  if (watcher === null) {
    return (
      <Panel title="Live evaluation" span={6} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  if (!watcher.configured) {
    return (
      <Panel title="Live evaluation" span={6} tone="telemetry">
        <p className="muted">
          {watcher.unconfigured_reason ??
            (activeRevision === null
              ? "no profile revision is active, so nothing is being evaluated"
              : `r${activeRevision} is active, and the watcher has not reported a pass yet; it starts with the market feed`)}
        </p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Live evaluation"
      span={6}
      tone="telemetry"
      aside={
        <>
          <Pill tone={RUN_TONE[watcher.run_state]}>{watcher.run_state}</Pill>
          <Pill tone="neutral">{watcher.authorising_arm}</Pill>
          {watcher.revision === null ? null : (
            <Pill tone={watcher.revision === activeRevision ? "neutral" : "warn"}>
              {`evaluating r${watcher.revision}`}
            </Pill>
          )}
        </>
      }
    >
      {watcher.run_state_detail === null ? null : (
        <p className="muted">{watcher.run_state_detail}</p>
      )}
      {watcher.past_close_by ? (
        <p className="muted">
          boxes closing: the profile's close-by has passed, so every open box is being closed
        </p>
      ) : watcher.past_entries_stop ? (
        <p className="muted">
          entries closed: the profile's entry stop has passed; open boxes are still watched for
          their exits until the close-by
        </p>
      ) : null}
      {watcher.entries_stopped ? (
        <p className="muted">
          entries stopped
          {watcher.entries_stopped_reason === null
            ? ""
            : `: ${watcher.entries_stopped_reason}`}
        </p>
      ) : null}
      <Counts watcher={watcher} />
      <Admission watcher={watcher} />
      <DayClose watcher={watcher} />
      <InFlight watcher={watcher} />
      <QuoteAgreement quote={quote} />
      <Proposals rows={watcher.proposals_detail} />
      <Exits rows={watcher.exits_detail} />
    </Panel>
  );
});
