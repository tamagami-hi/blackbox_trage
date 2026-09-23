import { memo } from "react";
import { Facts, Group, Panel } from "../../components/Panel";
import { Pill } from "../../components/Pill";
import { useEngine } from "../../stores/engine";
import type { ExitSignalView, ProposalView, WatcherView } from "../../types/api";

/**
 * What the controls beside this are currently doing.
 *
 * Every number here is the engine's, read from the snapshot and never computed
 * from the draft. That distinction is the point of the panel: the draft is what
 * *would* apply, these are the admissions the *active* revision is making right
 * now, and an operator comparing the two is the whole reason to edit settings
 * next to live evaluation rather than on a page of its own.
 */
const RUN_TONE = {
  running: "good",
  draining: "warn",
  stopped: "off",
} as const;

function Counts({ watcher }: { watcher: WatcherView }) {
  const depth = watcher.authorising_arm === "depth_aware";
  return (
    <Group label="This pass">
      <table className="limits">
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
      </table>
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
          ["base budget", watcher.base_budget],
          ["effective budget", watcher.effective_budget],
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
      <table className="limits">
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
          {rows.map((row) => (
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
      </table>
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
      <table className="limits">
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
          {rows.map((row) => (
            <tr key={`${row.intent}-${row.reason}`}>
              <td>{row.intent}</td>
              <td>{row.reason}</td>
              <td className="n">{row.net_pnl}</td>
              <td className="n">{row.realisable_net}</td>
              <td className="n">{row.remaining_edge}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Group>
  );
}

export const LiveEvaluation = memo(function LiveEvaluation() {
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);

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
            "no profile revision is active, so nothing is being evaluated"}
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
        </>
      }
    >
      {watcher.run_state_detail === null ? null : (
        <p className="muted">{watcher.run_state_detail}</p>
      )}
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
      <Proposals rows={watcher.proposals_detail} />
      <Exits rows={watcher.exits_detail} />
    </Panel>
  );
});
