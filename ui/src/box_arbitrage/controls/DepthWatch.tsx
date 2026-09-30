import { NumberField, Toggle } from "../../components/Field";
import { Group } from "../../components/Panel";
import { formatInteger } from "../../components/Value";
import { useEngine } from "../../stores/engine";
import type { AtQuoteView, RealTimeView, WatcherSettings } from "../../types/api";

const MAX_NEAR_PERCENT = 99;
const MAX_NEAR_LINGER_MS = 300_000;

function DepthStageMetric() {
  const passed = useEngine((store) => store.snapshot?.watcher.deep_passed ?? 0);
  const waiting = useEngine((store) => store.snapshot?.watcher.deep_awaiting ?? 0);
  const short = useEngine((store) => store.snapshot?.watcher.deep_short ?? 0);
  return (
    <p className="muted" aria-label="depth stage metric">
      {`latest pass on 20 levels: ${passed} passed, ${waiting} awaiting depth, ${short} short`}
    </p>
  );
}

function signedMillis(micros: number): string {
  const millis = micros / 1_000;
  return `${millis > 0 ? "+" : ""}${millis.toFixed(1)} ms`;
}

function realTimeLine(real: RealTimeView, watched: number): string {
  if (watched === 0) {
    return "real time: no contract on the depth feed yet";
  }
  if (real.compared === 0 && real.depth_touches + real.main_touches === 0) {
    return "real time: no contract has both its books live yet, so the feeds are not compared";
  }
  const lead =
    real.lead_us.p50 === null
      ? "no touch shown by both yet"
      : `median lead ${signedMillis(real.lead_us.p50)}`;
  return `real time: ${formatInteger(real.depth_updates_last_second)} updates a second on 20 levels against the main feed's ${formatInteger(
    real.main_updates_last_second,
  )}; touches missed ${formatInteger(real.missed_by_depth)} by 20 levels, ${formatInteger(
    real.missed_by_main,
  )} by the main feed; ${lead}`;
}

function DepthRealTimeMetric() {
  const real = useEngine((store) => store.snapshot?.feed.depth.real_time ?? null);
  const watched = useEngine((store) => store.snapshot?.feed.market_data.deep_books ?? 0);
  return (
    <p className="muted" aria-label="depth real time metric">
      {real === null ? "real time: waiting for the engine" : realTimeLine(real, watched)}
    </p>
  );
}

export function atQuoteLine(quote: AtQuoteView): string {
  if (quote.compared === 0 && quote.touch_gap.samples === 0) {
    return "at Dhan's quote: no quote call has covered a 20-level book yet";
  }
  return `at Dhan's quote: the 20-level touch sits ${quote.touch_gap.p50 ?? "₹0.00"} from the quote at the median, ${
    quote.touch_gap.p90 ?? "₹0.00"
  } at the 90th, over ${formatInteger(quote.compared)} contracts; 20-level passed, quote refused: ${formatInteger(
    quote.deep_passed_quote_refused,
  )}`;
}

function DepthQuoteMetric() {
  const quote = useEngine((store) => store.snapshot?.feed.depth.at_quote ?? null);
  return (
    <p className="muted" aria-label="depth quote agreement metric">
      {quote === null ? "at Dhan's quote: waiting for the engine" : atQuoteLine(quote)}
    </p>
  );
}

function PromotionMetric() {
  const waiting = useEngine((store) => store.snapshot?.watcher.promotions_waiting ?? 0);
  const promoted = useEngine((store) => store.snapshot?.watcher.promotions_promoted ?? 0);
  const refused = useEngine((store) => store.snapshot?.watcher.promotions_refused ?? 0);
  return (
    <p className="muted" aria-label="promotion quote metric">
      {`waiting for Dhan's quote: ${formatInteger(waiting)} · promoted to the 20-level socket: ${formatInteger(
        promoted,
      )} · refused at the quote this run: ${formatInteger(refused)}`}
    </p>
  );
}

export function DepthWatchGroup({
  watcher,
  setWatcher,
}: {
  watcher: WatcherSettings;
  setWatcher: (change: Partial<WatcherSettings>) => void;
}) {
  return (
    <Group label="20-level depth">
      <Toggle
        label="quote before 20-level"
        hint="On, a box the 5-level feed qualifies or finds near is priced at Dhan's quote before its legs go on the 20-level socket, and goes on only if it still reaches its near share of the gate there (the gate with near off); a box the quote refuses is held until its feed book moves, and its entry waits with it. Off, the feed's list goes straight onto the 20-level socket. The operator keeps it on until the watcher can filter bad boxes on the 20-level data."
        value={watcher.quote_before_depth ?? true}
        onChange={(quote_before_depth) => setWatcher({ quote_before_depth })}
        reason={
          watcher.quote_before_depth ?? true
            ? "Dhan's quote filters boxes before the 20-level socket"
            : "the feed's list goes straight to the 20-level socket"
        }
      />
      <PromotionMetric />
      <Toggle
        label="20-level confirmation"
        hint="On, a box that qualifies on the 5-level feed is walked again on Dhan's 20-level book, with the same pad, charges and gate, before it goes to Dhan's quote. A box whose legs have no 20-level book yet waits. Off, the 20-level book is watched and shown but does not gate an entry."
        value={watcher.twenty_level_confirmation ?? false}
        onChange={(twenty_level_confirmation) =>
          setWatcher(
            twenty_level_confirmation
              ? { twenty_level_confirmation }
              : { twenty_level_confirmation, twenty_level_decides: false },
          )
        }
        reason={
          watcher.twenty_level_confirmation
            ? "an entry needs the 20-level book to agree"
            : "the 20-level book does not gate entries"
        }
      />
      <DepthRealTimeMetric />
      <Toggle
        label="20-level decides"
        hint="On, a box whose four legs all have a live 20-level book is decided on those books alone: one the 5-level feed prices under the gate is proposed when the 20-level walk clears it, and one the 5-level feed passes is held back when the 20-level walk falls short. A box without four live books is decided on the 5-level feed and waits for depth. Dhan's quote still gates every order. Needs 20-level confirmation on."
        value={watcher.twenty_level_decides ?? false}
        disabled={!(watcher.twenty_level_confirmation ?? false)}
        onChange={(twenty_level_decides) => setWatcher({ twenty_level_decides })}
        reason={
          watcher.twenty_level_confirmation
            ? watcher.twenty_level_decides
              ? "the 20-level book decides where all four legs have one"
              : "the 5-level feed must pass first"
            : "needs 20-level confirmation on"
        }
      />
      <DepthQuoteMetric />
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
      <DepthStageMetric />
    </Group>
  );
}
