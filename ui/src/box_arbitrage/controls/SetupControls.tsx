import { memo } from "react";
import { Choice, MoneyField, NumberField, Toggle } from "../../components/Field";
import { Group } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import type { Band, MarginSource } from "../../types/api";
import { BudgetLedger } from "../panels/BudgetLedger";
import { ControlPanel } from "./ControlPanel";

const MAX_MARGIN_REFRESH_SECONDS = 22_500;
const MIN_MARGIN_PAD_PERCENT = 100;
const MAX_MARGIN_PAD_PERCENT = 500;
const MAX_LOTS_PER_BOX = 100;
const MIN_SELECTOR_REFRESH_MS = 10;
const MAX_SELECTOR_REFRESH_MS = 60_000;
const MIN_DAYS_TO_EXPIRY = 1;
const MAX_DAYS_TO_EXPIRY = 30;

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

function Eligible() {
  const eligible = useEngine((store) => store.snapshot?.evaluation?.eligible_strikes ?? null);
  return eligible === null ? null : (
    <p className="muted">{eligible} strikes eligible in the live universe</p>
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

export const UniverseControls = memo(function UniverseControls() {
  return (
    <ControlPanel title="Universe and selector">
      {({ selector, watcher, execution, setSelector, setWatcher, setExecution }) => {
        const noDirection = !watcher.long_boxes && !watcher.short_boxes;
        return (
          <>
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
              <Eligible />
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
          </>
        );
      }}
    </ControlPanel>
  );
});

function MarginFields() {
  const mode = useEngine((store) => store.snapshot?.runtime.mode ?? "idle");
  return (
    <ControlPanel title="Margin and budget">
      {({ margin, setMargin }) => (
        <>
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
        </>
      )}
    </ControlPanel>
  );
}

export const MarginControls = memo(MarginFields);
