import { memo } from "react";
import { Group, Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { useEngine } from "../../stores/engine";
import type { ExitSignalView, ProposalView } from "../../types/api";
import { largestFirst } from "../telemetry/newest";
import { paiseOf } from "../panels/BudgetLedger";
import { ScrollTable } from "../../components/ScrollTable";
import { QuoteAgreement } from "./QuoteAgreement";
import { Admission, Budget, DayClose, InFlight, StageOne, StageTwo } from "./EvaluationCards";
import { ChargesCard, ExitsCard, OrdersCard, RealTimeCard, UniverseCard } from "./LiveCards";

const RUN_TONE = {
  running: "good",
  draining: "warn",
  stopped: "off",
} as const;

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
      <p className="muted">after slippage, the safety buffer and charges both ways</p>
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
      <Panel title="Live evaluation" span={12} tone="telemetry">
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  if (!watcher.configured) {
    return (
      <Panel title="Live evaluation" span={12} tone="telemetry">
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
      span={12}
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
      <div className="eval-grid">
        <UniverseCard />
        <Admission watcher={watcher} />
        <Budget watcher={watcher} />
        <StageOne watcher={watcher} />
        <StageTwo watcher={watcher} />
        <RealTimeCard />
        <QuoteAgreement quote={quote} />
        <OrdersCard />
        <InFlight watcher={watcher} />
        <ExitsCard />
        <DayClose watcher={watcher} />
        <ChargesCard />
      </div>
      <Proposals rows={watcher.proposals_detail} />
      <Exits rows={watcher.exits_detail} />
    </Panel>
  );
});
