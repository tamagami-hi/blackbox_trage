import { memo } from "react";
import { Choice, MoneyField, NumberField, Toggle } from "../../components/Field";
import { Group } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import type { ExitFloor } from "../../types/api";
import { ControlPanel } from "./ControlPanel";

const MAX_EXPIRY_SAFETY_MINUTES = 360;
const MAX_MINIMUM_HOLD_MS = 300_000;
const MAX_EXIT_DEPTH_COVER = 4_294_967_295;
const MAX_PREQUOTE_PERCENT = 100;

function seconds(ms: number): string {
  return `${(ms / 1000).toFixed(2)} s`;
}

function HoldMetrics() {
  const waiting = useEngine((store) => store.snapshot?.watcher.exits_waiting_hold ?? 0);
  const deferred = useEngine((store) => store.snapshot?.watcher.exits_deferred_by_hold ?? 0);
  const awaiting = useEngine((store) => store.snapshot?.watcher.exits_awaiting_prequote ?? 0);
  const fastest = useEngine(
    (store) => store.snapshot?.execution.fastest_round_trip_ms ?? null,
  );
  return (
    <p className="muted" aria-label="minimum hold metrics">
      {`waiting out the hold now: ${waiting} · boxes whose exit it deferred: ${deferred} · past the hold, waiting for Dhan's pre-quote: ${awaiting} · fastest round trip today: ${
        fastest === null ? "no box closed yet" : seconds(fastest)
      }`}
    </p>
  );
}

export const ExitControls = memo(function ExitControls() {
  return (
    <ControlPanel title="Exits">
      {({ exits, setExits: set, watcher, setWatcher }) => (
        <>
          <p className="muted">
            These decide when an exit is worth taking. Neither drain asks the question:
            the 15:20 window and a kill both close everything, profit or loss.
          </p>

          <Group label="Convergence">
            <MoneyField
              label="convergence floor"
              hint="Below this remaining edge the box is treated as converged and closing is preferred to holding."
              paise={exits.convergence_floor_paise}
              onChange={(convergence_floor_paise) => set({ convergence_floor_paise })}
            />
            <NumberField
              label="convergence fraction"
              hint="The share of the original edge that must have converged before the floor applies."
              unit="%"
              value={exits.convergence_percent}
              min={0}
              max={100}
              onChange={(convergence_percent) => set({ convergence_percent })}
            />
          </Group>

          <Group label="Profit capture">
            <NumberField
              label="capture fraction"
              hint="The share of the entry's expected net that, once realisable, triggers a capture exit."
              unit="%"
              value={exits.profit_capture_percent}
              min={0}
              max={100}
              onChange={(profit_capture_percent) => set({ profit_capture_percent })}
            />
            <NumberField
              label="minimum capture ratio"
              hint="A floor on how much of the expected net a capture must actually realise."
              unit="%"
              value={exits.minimum_capture_percent}
              min={0}
              max={100}
              onChange={(minimum_capture_percent) => set({ minimum_capture_percent })}
            />
            <MoneyField
              label="minimum exit net"
              hint="An absolute floor. An exit worth less than this is not worth its own charges."
              paise={exits.minimum_exit_net_paise}
              onChange={(minimum_exit_net_paise) => set({ minimum_exit_net_paise })}
            />
            <MoneyField
              label="minimum exit net per unit"
              hint="Scales the floor with the box's quantity: the floor is the larger of the flat amount and this rate times lot size times lots. 0 keeps the flat floor alone."
              paise={exits.minimum_exit_net_per_unit_paise ?? 0}
              onChange={(minimum_exit_net_per_unit_paise) =>
                set({ minimum_exit_net_per_unit_paise })
              }
            />
            <Choice<ExitFloor>
              label="floor basis"
              hint="Whether the floors are measured against the realisable net, which carries the exit slippage allowance, or the net without it."
              value={exits.floor}
              options={[
                { value: "realisable_net", label: "realisable net" },
                { value: "net", label: "net" },
              ]}
              onChange={(floor) => set({ floor })}
            />
          </Group>

          <Group label="Minimum hold">
            <NumberField
              label="minimum hold"
              hint="A box may not close on its merits until it has been open this long, so no entry and exit fall inside it: a real round trip is not a millisecond. The operator set two seconds on 2026-09-25. A drain, a kill or the expiry guard still closes at once."
              unit="ms"
              value={exits.minimum_hold_ms ?? 0}
              min={0}
              max={MAX_MINIMUM_HOLD_MS}
              onChange={(minimum_hold_ms) => set({ minimum_hold_ms })}
            />
            <NumberField
              label="pre-quote share"
              hint="At this share of the minimum hold, an open box's four legs ride Dhan's quote calls, and once the hold ends its merit exit is decided on the first quote taken after that point, rather than on the feed or the 20-level book; a box past the hold with no such quote yet waits for one. The operator's value is 70: 1,400 ms of a 2,000 ms hold. A drain, a kill or the expiry guard never waits for it. 0 leaves it off, and exits are decided on the feed or the 20-level book as before."
              unit="% of hold"
              value={exits.prequote_percent ?? 0}
              min={0}
              max={MAX_PREQUOTE_PERCENT}
              onChange={(percent) => set({ prequote_percent: percent > 0 ? percent : null })}
            />
            <NumberField
              label="exit depth cover"
              hint="A merit exit waits until every closing leg's book at Dhan's quote holds this many times the held quantity, within its five levels, or on the 20-level book's twenty with the 20-level exit walk on, and each limit sits at the level that cover reaches, with the floor checked again as if every unit filled there (EXT-7). The operator's value is 2; any whole number is taken, to test against the market. A drain, a kill or the expiry guard never waits for it. 0 leaves it off."
              unit="× held"
              value={exits.exit_depth_cover ?? 0}
              min={0}
              max={MAX_EXIT_DEPTH_COVER}
              onChange={(cover) => set({ exit_depth_cover: cover > 0 ? cover : null })}
            />
            <HoldMetrics />
          </Group>

          <Group label="20-level exit walk">
            <Toggle
              label="20-level exit walk"
              hint="On, an exit's depth cover and its limits are walked on each leg's live 20-level book, all twenty levels on their own, never matched against Dhan's quote, while Dhan's quote must still hold the exit at the held quantity before it goes. A leg with no live 20-level book stays on Dhan's five. Off, every exit walk stays within Dhan's five quoted levels. Unwinds stay within Dhan's five either way. For after a live session shows which book the fills agree with."
              value={watcher.twenty_level_exits ?? false}
              onChange={(twenty_level_exits) => setWatcher({ twenty_level_exits })}
              reason={
                watcher.twenty_level_exits
                  ? "exit limits come from the 20-level book"
                  : "exit limits come from Dhan's five quoted levels"
              }
            />
          </Group>

          <Group label="Expiry safety">
            <NumberField
              label="expiry safety"
              hint="How many minutes before the 15:30 close on its expiry day a box is closed regardless of economics, when no profitable exit has fired first. 210 of 215 underlyings settle physically, so this is a delivery guard rather than a preference. Zero opens the window only at the close."
              unit="minutes"
              value={exits.expiry_safety_minutes}
              min={0}
              max={MAX_EXPIRY_SAFETY_MINUTES}
              onChange={(expiry_safety_minutes) => set({ expiry_safety_minutes })}
            />
          </Group>
        </>
      )}
    </ControlPanel>
  );
});
