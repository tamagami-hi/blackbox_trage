import { memo } from "react";
import { Choice, MoneyField, NumberField, Toggle } from "../../components/Field";
import { Group, Panel } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import { useProfile } from "../stores/profile";
import type {
  Band,
  Duplication,
  ExecutionSettings,
  MarginSource,
  MarginSettings,
  SelectorSettings,
  WatcherSettings,
} from "../../types/api";
import { BudgetLedger } from "../panels/BudgetLedger";
import { DepthWatchGroup } from "./DepthWatch";

export function paceLine(intervalMs: number, coverMs: number): string {
  if (intervalMs === 0) {
    return "the selector has not run yet";
  }
  const seconds = (millis: number) => `${(millis / 1_000).toFixed(1)} s`;
  if (coverMs > 0 && coverMs >= intervalMs) {
    return `running every ${seconds(intervalMs)}: Margin Sense needs ${seconds(
      coverMs,
    )} to measure the boxes the last re-centre added`;
  }
  return `running every ${seconds(intervalMs)}, as set`;
}

function SelectorPace() {
  const interval = useEngine((store) => store.snapshot?.evaluation.selector_interval_ms ?? 0);
  const cover = useEngine((store) => store.snapshot?.evaluation.selector_cover_ms ?? 0);
  return (
    <p className="muted" aria-label="selector pace">
      {paceLine(interval, cover)}
    </p>
  );
}

const MIN_HEARTBEAT_MS = 5;
const MAX_HEARTBEAT_MS = 1_000;
const MAX_MARGIN_REFRESH_SECONDS = 22_500;
const MIN_MARGIN_PAD_PERCENT = 100;
const MAX_MARGIN_PAD_PERCENT = 500;
const MAX_LOTS_PER_BOX = 100;
const MIN_SELECTOR_REFRESH_MS = 10;
const MAX_SELECTOR_REFRESH_MS = 60_000;
const MIN_DAYS_TO_EXPIRY = 1;
const MAX_DAYS_TO_EXPIRY = 30;

const MAX_DEPTH_PAD_PERCENT = 90;

function DepthPadMetric() {
  const thinned = useEngine((store) => store.snapshot?.watcher.depth_thinned ?? 0);
  const applied = useEngine((store) => store.snapshot?.watcher.depth_pad_percent ?? 0);
  return (
    <p className="muted" aria-label="depth pad metric">
      {`strikes the ${applied}% pad left too thin for the size in the latest pass: ${thinned}`}
    </p>
  );
}

function MarginGapLine() {
  const gap = useEngine((store) => store.snapshot?.execution.margin_gap ?? null);
  return (
    <p className="muted" aria-label="margin gap metric">
      {gap === null || gap.samples === 0
        ? "exact margin against Margin Sense: no entry measured yet"
        : `exact margin against Margin Sense: median ${gap.p50 ?? "+0.00%"} · 90th ${
            gap.p90 ?? "+0.00%"
          } · ${gap.samples} entries`}
    </p>
  );
}

export const EntryControls = memo(function EntryControls() {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);
  const mode = useEngine((store) => store.snapshot?.runtime.mode ?? "idle");
  const eligible = useEngine(
    (store) => store.snapshot?.evaluation?.eligible_strikes ?? null,
  );

  if (draft === null) {
    return (
      <Panel title="Entry" span={6} tone="control">
        <p className="muted">no profile is loaded</p>
      </Panel>
    );
  }

  const selector = draft.selector as SelectorSettings | undefined;
  const margin = draft.margin as MarginSettings | undefined;
  const watcher = draft.watcher as WatcherSettings | undefined;
  const execution = draft.execution as ExecutionSettings | undefined;
  if (
    selector === undefined ||
    margin === undefined ||
    watcher === undefined ||
    execution === undefined
  ) {
    return (
      <Panel title="Entry" span={6} tone="control">
        <p className="error">
          this profile is missing a group the console edits, so it is shown rather
          than guessed at
        </p>
      </Panel>
    );
  }

  const setSelector = (change: Partial<SelectorSettings>) =>
    edit((held) => ({ ...held, selector: { ...selector, ...change } }));
  const setMargin = (change: Partial<MarginSettings>) =>
    edit((held) => ({ ...held, margin: { ...margin, ...change } }));
  const setWatcher = (change: Partial<WatcherSettings>) =>
    edit((held) => ({ ...held, watcher: { ...watcher, ...change } }));
  const setExecution = (change: Partial<ExecutionSettings>) =>
    edit((held) => ({ ...held, execution: { ...execution, ...change } }));

  const noDirection = !watcher.long_boxes && !watcher.short_boxes;

  return (
    <Panel title="Entry" span={6} tone="control">
      <Group label="Box size">
        <NumberField
          label="lots per box"
          hint="Every leg trades this many lots. One lot is the underlying's own lot size, which differs from one underlying to the next, so a one-lot box is a different quantity on each. Edge, charges, the per-unit thresholds and margin are all computed on lot size times lots."
          unit="lots"
          value={execution.lot_multiplier}
          min={1}
          max={MAX_LOTS_PER_BOX}
          onChange={(lot_multiplier) => setExecution({ lot_multiplier })}
        />
      </Group>

      <Group label="Selector">
        <Choice<Band>
          label="box around ATM"
          hint="How many strikes either side of the money the scan covers. Wider bands price more pairs per pass."
          value={selector.band}
          options={[
            { value: "one", label: "±1" },
            { value: "two", label: "±2" },
            { value: "three", label: "±3" },
          ]}
          onChange={(band) => setSelector({ band })}
        />
        <NumberField
          label="selector refresh"
          hint="How often the selector re-centres each underlying's strike window on the money, on its own timer. It is not triggered by the watcher: the watcher prices whatever window was last published. A window built before a feed reconnect is never priced against the new feed. Nothing is evaluated until this is set."
          unit="ms"
          value={selector.refresh_ms ?? 0}
          min={MIN_SELECTOR_REFRESH_MS}
          max={MAX_SELECTOR_REFRESH_MS}
          onChange={(refresh_ms) => setSelector({ refresh_ms })}
        />
        <SelectorPace />
        <NumberField
          label="min days to expiry"
          hint="The front series must be at least this many trading days away, counting weekends and listed holidays out. A nearer series is skipped for the next one. 1 keeps today's expiry out, which matters because most F&O underlyings are physically settled stock options. Takes effect when the universe is next built, each trading morning or on an engine restart; the running feed is not resubscribed."
          unit="days"
          value={selector.min_days_to_expiry ?? MIN_DAYS_TO_EXPIRY}
          min={MIN_DAYS_TO_EXPIRY}
          max={MAX_DAYS_TO_EXPIRY}
          onChange={(min_days_to_expiry) => setSelector({ min_days_to_expiry })}
        />
        {eligible === null ? null : (
          <p className="muted">{eligible} strikes eligible in the live universe</p>
        )}
      </Group>

      <Group label="Margin">
        <MoneyField
          label="entered trade budget"
          hint="The capital this engine may commit. Margin is a capital requirement, not a deduction from edge."
          paise={margin.entered_budget_paise}
          onChange={(entered_budget_paise) => setMargin({ entered_budget_paise })}
        />
        <Choice<MarginSource>
          label="authoritative source"
          hint="Which figure gates admission. The account margin is Dhan's /fundlimit figure plus what this engine holds, rebased after every terminal box. It decides only in live trading; in paper the broker's funds are read and shown, never used."
          value={margin.authoritative_source}
          options={[
            { value: "entered_budget", label: "entered budget" },
            {
              value: "account_margin",
              label: "account margin",
              unavailable:
                mode === "live"
                  ? undefined
                  : "in paper the broker's funds never decide, so this would report no authoritative budget and admit nothing",
            },
          ]}
          onChange={(authoritative_source) => setMargin({ authoritative_source })}
        />
        <Toggle
          label="increase with realised profit"
          hint="Raise the effective budget by every gain realised since the entered budget was last changed, across trading days. The executioner's closed boxes feed it; paper and live alike."
          value={margin.increase_with_realised_profit}
          onChange={(increase_with_realised_profit) =>
            setMargin({ increase_with_realised_profit })
          }
        />
        <Toggle
          label="decrease with realised loss"
          hint="Lower the effective budget by every loss realised since the entered budget was last changed, across trading days. Independent of the increase above. If an earlier day's journal cannot be read, a budget that follows it is unknown and no entry is admitted."
          value={margin.decrease_with_realised_loss}
          onChange={(decrease_with_realised_loss) =>
            setMargin({ decrease_with_realised_loss })
          }
        />
        <div aria-label="authoritative margin, live">
          <BudgetLedger />
        </div>
        <NumberField
          label="margin sense refresh"
          hint="How long one box's measurement is trusted before the rotation measures it again. After three intervals it is stale and blocks entries on that box rather than reading as a number. 0 measures each width once per session. A failed call is retried after a minute."
          unit="s"
          value={margin.refresh_seconds ?? 0}
          min={0}
          max={MAX_MARGIN_REFRESH_SECONDS}
          onChange={(refresh_seconds) => setMargin({ refresh_seconds })}
        />
        <NumberField
          label="margin pad"
          hint="The rotating margin table measures one lot for every exact box inside the selector's band, priced at the touch, from Dhan's documented request form, which is not yet confirmed against a live call. One box's margin never stands in for another's. The pad inflates that estimate before it is compared with headroom, so its errors exclude affordable boxes rather than admit unaffordable ones. Nothing is admitted until it is set."
          unit="%"
          value={margin.pad_percent ?? 0}
          min={MIN_MARGIN_PAD_PERCENT}
          max={MAX_MARGIN_PAD_PERCENT}
          onChange={(pad_percent) => setMargin({ pad_percent })}
        />
        <MarginGapLine />
      </Group>

      <Group label="Watcher">
        <NumberField
          label="heartbeat"
          hint="How often the latest snapshot is evaluated. An overrun skips the backlog rather than queueing it."
          unit="ms"
          value={watcher.heartbeat_ms}
          min={MIN_HEARTBEAT_MS}
          max={MAX_HEARTBEAT_MS}
          onChange={(heartbeat_ms) => setWatcher({ heartbeat_ms })}
        />
        <MoneyField
          label="entry gate"
          hint="Expected net for the whole box, after both slippage allowances and the safety buffer. Not gross."
          paise={watcher.entry_gate_paise}
          onChange={(entry_gate_paise) => setWatcher({ entry_gate_paise })}
        />
        <MoneyField
          label="safety buffer"
          hint="A flat deduction from expected net. Not margin and not a realised fee."
          paise={watcher.safety_buffer_paise}
          onChange={(safety_buffer_paise) => setWatcher({ safety_buffer_paise })}
        />
        <MoneyField
          label="entry slippage"
          hint="Deducted from expected net at the gate. Dropped after the fill, because the real deterioration is already inside the filled debit."
          paise={watcher.entry_slippage_paise}
          onChange={(entry_slippage_paise) => setWatcher({ entry_slippage_paise })}
        />
        <MoneyField
          label="exit slippage"
          hint="Deducted at the gate and again in the exit predicates. Configured separately from entry on purpose."
          paise={watcher.exit_slippage_paise}
          onChange={(exit_slippage_paise) => setWatcher({ exit_slippage_paise })}
        />
      </Group>

      <Group label="Per unit">
        <MoneyField
          label="entry gate per unit"
          hint="Scales the entry gate with the box's quantity: the gate is the larger of the flat amount and this rate times lot size times lots. 0 keeps the flat gate alone. Evens out underlyings whose lot sizes differ."
          paise={watcher.entry_gate_per_unit_paise ?? 0}
          onChange={(entry_gate_per_unit_paise) => setWatcher({ entry_gate_per_unit_paise })}
        />
        <MoneyField
          label="safety buffer per unit"
          hint="The buffer is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat buffer alone."
          paise={watcher.safety_buffer_per_unit_paise ?? 0}
          onChange={(safety_buffer_per_unit_paise) =>
            setWatcher({ safety_buffer_per_unit_paise })
          }
        />
        <MoneyField
          label="entry slippage per unit"
          hint="The entry allowance is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat allowance alone."
          paise={watcher.entry_slippage_per_unit_paise ?? 0}
          onChange={(entry_slippage_per_unit_paise) =>
            setWatcher({ entry_slippage_per_unit_paise })
          }
        />
        <MoneyField
          label="exit slippage per unit"
          hint="The exit allowance, at the gate and in the exit predicates, is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat allowance alone."
          paise={watcher.exit_slippage_per_unit_paise ?? 0}
          onChange={(exit_slippage_per_unit_paise) =>
            setWatcher({ exit_slippage_per_unit_paise })
          }
        />
      </Group>

      <Group label="Directions">
        <Toggle
          label="long boxes"
          value={watcher.long_boxes}
          onChange={(long_boxes) => setWatcher({ long_boxes })}
          reason={noDirection ? "at least one direction must be enabled" : undefined}
        />
        <Toggle
          label="short boxes"
          value={watcher.short_boxes}
          onChange={(short_boxes) => setWatcher({ short_boxes })}
          reason={noDirection ? "at least one direction must be enabled" : undefined}
        />
      </Group>

      <Group label="Admission">
        <Choice<Duplication>
          label="duplication"
          hint="One per underlying: only the box with the highest expected net (the most profit after every charge, slippage allowance and the safety buffer) may enter, and none while a box on that underlying is open, closing, unwinding or in flight. Multiple per underlying: every box that clears the gate may enter, one per strike pair in its better direction, and a pair already open or in flight in either direction is not priced again until that box is finished; headroom goes to the highest expected nets first."
          value={watcher.duplication}
          options={[
            { value: "highest_expected_net", label: "one per underlying, max profit" },
            { value: "multiple_per_underlying", label: "multiple per underlying" },
          ]}
          onChange={(duplication) => setWatcher({ duplication })}
        />
        <Toggle
          label="quantity awareness"
          hint="On, an entry must be backed by real depth for the whole size. Off evaluates the touch alone. Both arms are computed every pass; this selects which one may authorise. Live trading enters only on the depth-aware arm."
          value={watcher.quantity_aware}
          onChange={(quantity_aware) => setWatcher({ quantity_aware })}
          reason={
            watcher.quantity_aware
              ? "five-level depth authorises"
              : "the touch authorises, with no quantity sufficiency"
          }
        />
        <NumberField
          label="depth pad"
          hint="Before the depth-aware arm walks a leg's book, every level's quantity is cut by this share, rounded down, so the box qualifies only if the whole size fits the thinner book, and the limit reaches as deep as that walk needs. It allows for other traders taking the same levels first. The touch arm ignores size, so the pad does not touch it."
          unit="%"
          value={watcher.depth_pad_percent ?? 0}
          min={0}
          max={MAX_DEPTH_PAD_PERCENT}
          onChange={(depth_pad_percent) => setWatcher({ depth_pad_percent })}
        />
        <DepthPadMetric />
      </Group>
      <DepthWatchGroup watcher={watcher} setWatcher={setWatcher} />
    </Panel>
  );
});
