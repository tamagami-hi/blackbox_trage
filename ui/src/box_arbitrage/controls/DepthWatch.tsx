import { memo } from "react";
import { NumberField, Toggle } from "../../components/Field";
import { Group } from "../../components/Panel";
import type { WatcherSettings } from "../../types/api";
import { ControlPanel } from "./ControlPanel";

const MAX_NEAR_PERCENT = 99;
const MAX_NEAR_LINGER_MS = 300_000;

export function DepthWatchGroup({
  watcher,
  setWatcher,
  requireQuote = () => undefined,
}: {
  watcher: WatcherSettings;
  setWatcher: (change: Partial<WatcherSettings>) => void;
  requireQuote?: () => void;
}) {
  const feedEnabled = watcher.twenty_level_feed ?? true;
  return (
    <Group label="20-level depth">
      <Toggle
        label="20-level websocket"
        hint="Off, the depth sockets close and Stage 2 is bypassed. Stage 1 still finds qualifying boxes, Dhan's quote rechecks their entry gate and exact margin before orders, and open boxes ride the shared quote poll for marks and exits. The qualifying table keeps the same gate and near-share rule."
        value={feedEnabled}
        onChange={(twenty_level_feed) => {
          setWatcher(twenty_level_feed ? { twenty_level_feed } : {
            twenty_level_feed,
            twenty_level_confirmation: false,
            twenty_level_decides: false,
            twenty_level_exits: false,
          });
          if (!twenty_level_feed) {
            requireQuote();
          }
        }}
        reason={feedEnabled ? "depth sockets enabled" : "Stage 1 entries and quote polling; Stage 2 bypassed"}
      />
      <Toggle
        label="quote before 20-level"
        hint="On, a box the 5-level feed qualifies or finds near is priced at Dhan's quote before its legs go on the 20-level socket, and goes on only if it still reaches its near share of the gate there (the gate with near off); a box the quote refuses is held until its feed book moves, and its entry waits with it. Off, the feed's list goes straight onto the 20-level socket. The operator keeps it on until the watcher can filter bad boxes on the 20-level data."
        value={watcher.quote_before_depth ?? true}
        disabled={!feedEnabled}
        onChange={(quote_before_depth) => setWatcher({ quote_before_depth })}
        reason={
          watcher.quote_before_depth ?? true
            ? "Dhan's quote filters boxes before the 20-level socket"
            : "the feed's list goes straight to the 20-level socket"
        }
      />
      <Toggle
        label="20-level confirmation"
        hint="On, a box that qualifies on the 5-level feed is walked again on Dhan's 20-level book, with the same pad, charges and gate, before it goes to Dhan's quote. A box whose legs have no 20-level book yet waits. Off, entries bypass Stage 2 and go straight to the quote and exact-margin checks. This switch leaves the sockets running; turn off 20-level websocket to use quotes for box tracking too."
        value={watcher.twenty_level_confirmation ?? false}
        disabled={!feedEnabled}
        onChange={(twenty_level_confirmation) => {
          setWatcher(
            twenty_level_confirmation
              ? { twenty_level_confirmation }
              : { twenty_level_confirmation, twenty_level_decides: false },
          )
          if (!twenty_level_confirmation) {
            requireQuote();
          }
        }}
        reason={
          watcher.twenty_level_confirmation
            ? "an entry must clear the 20-level gate"
            : "entries bypass Stage 2 for quote checks"
        }
      />
      <Toggle
        label="20-level decides"
        hint="On, a box whose four legs all have a live 20-level book is decided on those books alone: one the 5-level feed prices under the gate is proposed when the 20-level walk clears it, and one the 5-level feed passes is held back when the 20-level walk falls short. A box without four live books is decided on the 5-level feed and waits for depth. Dhan's quote still gates every order. Needs 20-level confirmation on."
        value={watcher.twenty_level_decides ?? false}
        disabled={!feedEnabled || !(watcher.twenty_level_confirmation ?? false)}
        onChange={(twenty_level_decides) => {
          setWatcher({ twenty_level_decides });
          if (!twenty_level_decides) {
            requireQuote();
          }
        }}
        reason={
          watcher.twenty_level_confirmation
            ? watcher.twenty_level_decides
              ? "the 20-level book decides where all four legs have one"
              : "the 5-level feed must pass first"
            : "needs 20-level confirmation on"
        }
      />
      <NumberField
        label="near share"
        hint="A box whose expected net reaches this share of its entry gate, without clearing it, is shown as near in the opportunity table and its legs are put on the 20-level feed ahead of time. 0 leaves only open and qualifying boxes on the feed."
        unit="%"
        value={watcher.near_percent ?? 0}
        min={0}
        max={MAX_NEAR_PERCENT}
        onChange={(near_percent) =>
          near_percent > 0
            ? setWatcher({ near_percent })
            : setWatcher({ near_percent: null, near_linger_ms: null })
        }
      />
      <NumberField
        label="near linger"
        hint="How long a box stays on the 20-level feed after it was last near or qualifying, so the subscriptions do not change on every pass. Set it together with the near share."
        unit="ms"
        value={watcher.near_linger_ms ?? 0}
        min={0}
        max={MAX_NEAR_LINGER_MS}
        onChange={(near_linger_ms) => setWatcher({ near_linger_ms })}
      />
    </Group>
  );
}

export const StageTwoControls = memo(function StageTwoControls() {
  return (
    <ControlPanel title="Stage 2 · 20 levels">
      {({ watcher, setWatcher, setExecution }) => (
        <DepthWatchGroup watcher={watcher} setWatcher={setWatcher} requireQuote={() => setExecution({ quote_before_orders: true })} />
      )}
    </ControlPanel>
  );
});
