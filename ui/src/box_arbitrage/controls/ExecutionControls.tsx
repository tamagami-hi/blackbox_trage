import { memo } from "react";
import { Choice, NumberField, TimeField, Toggle } from "../../components/Field";
import { Group } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import type { OrderType, ProductKind, Validity } from "../../types/api";
import { ControlPanel } from "./ControlPanel";

const MAX_SHARE_PERCENT = 100;
const MIN_ORDER_STREAM_TAIL_MS = 1_000;
const MAX_ORDER_STREAM_TAIL_MS = 900_000;
const MAX_RETRY_ATTEMPTS = 10;
const MAX_REQUOTE_ATTEMPTS = 10;
const MAX_AGGRESSIVE_LIMIT_TICKS = 100;
const OPEN_MINUTE = 9 * 60 + 15;
const CLOSE_MINUTE = 15 * 60 + 30;
const MIN_ENTRY_STOP_LEAD_MINUTES = 5;

export const OrderControls = memo(function OrderControls() {
  const live = useEngine(
    (store) =>
      store.snapshot?.switches?.find((entry) => entry.key === "live_trading")?.value ?? false,
  );
  return (
    <ControlPanel title="Entries and orders">
      {({ execution, setExecution: set }) => {
        return (
          <>
            <Group label="Order">
              <Choice<OrderType>
                label="order type"
                hint="Every limit here is marketable: it is priced at the worst depth level the quantity needs, so a buy crosses to the ask and a sell to the bid. An aggressive limit adds a few ticks of room past that, trading a little edge for a better chance of filling if the book moves before the order arrives. Every order is a limit, a drain included (ORD-1): a drain is priced on Dhan's quote and goes one tick deeper on each attempt."
                value={execution.order_type}
                options={[
                  { value: "limit", label: "LIMIT" },
                  { value: "aggressive_limit", label: "AGGRESSIVE LIMIT" },
                  {
                    value: "market",
                    label: "MARKET",
                    unavailable:
                      "refused for entries: the entry gate prices the limit it walked, so a market fill surrenders the only thing the strategy earns",
                  },
                ]}
                onChange={(order_type) => set({ order_type })}
              />
              {execution.order_type === "aggressive_limit" ? (
                <NumberField
                  label="aggressive allowance"
                  hint="Ticks past the walked price: above it for a buy, below it for a sell, never below one tick. The entry gate still prices the walked limit, so every tick used is edge given up."
                  unit="ticks"
                  value={execution.aggressive_limit_ticks ?? 0}
                  min={1}
                  max={MAX_AGGRESSIVE_LIMIT_TICKS}
                  onChange={(aggressive_limit_ticks) => set({ aggressive_limit_ticks })}
                />
              ) : null}
              <Choice<Validity>
                label="validity"
                hint="Neither choice guarantees all four legs execute. IOC cancels the unfilled remainder rather than resting it. Paper cancels any unfilled remainder at once, so the two behave alike until orders are live; the choice is journaled on every intent."
                value={execution.validity}
                options={[
                  { value: "day", label: "DAY" },
                  { value: "ioc", label: "IOC" },
                ]}
                onChange={(validity) => set({ validity })}
              />
              <Choice<ProductKind>
                label="product"
                hint="Carried identically on all four legs. A holding policy must never change it silently."
                value={execution.product}
                options={[
                  { value: "margin", label: "MARGIN" },
                  { value: "intraday", label: "INTRADAY" },
                ]}
                onChange={(product) => set({ product })}
              />
            </Group>
            <Group label="Unconfirmed legs">
              <NumberField
                label="confirmation poll"
                hint="All or none: while any leg of a box has no broker update, the box's live P&L is compared with the expected net it was entered on. When it falls to this share of that net, the legs' status is read from the broker. With an expected net of ₹1,000, 80% reads at ₹800. No timer stands in for it."
                unit="%"
                value={execution.confirmation_poll_percent ?? 0}
                min={1}
                max={MAX_SHARE_PERCENT}
                onChange={(confirmation_poll_percent) => set({ confirmation_poll_percent })}
              />
              <NumberField
                label="rewind"
                hint="When the live P&L of a box with an unconfirmed leg falls to this share of its expected net, every filled leg is reversed and every working order cancelled. It must sit below the confirmation poll: 10% rewinds at ₹100 of ₹1,000. A leg the broker rejects rewinds the box at once, with no threshold. Paper confirms every leg at once, so these act only on live legs."
                unit="%"
                value={execution.rewind_percent ?? 0}
                min={0}
                max={MAX_SHARE_PERCENT - 1}
                onChange={(rewind_percent) => set({ rewind_percent })}
              />
              <NumberField
                label="retry share"
                hint="The share of the expected net a box must still earn at a fresh Dhan quote, with the entry gate, to be tried again there once its retries are spent: 90% re-tries a ₹1,000 box while it would still earn ₹900 at that quote. It must sit above the confirmation poll. A refusal rewinds the box at once, and a leg whose fate is unknown is read from the broker, never placed blind."
                unit="%"
                value={execution.retry_percent ?? 0}
                min={1}
                max={MAX_SHARE_PERCENT}
                onChange={(retry_percent) => set({ retry_percent })}
              />
              <NumberField
                label="retry attempts"
                hint="How many times each leg that could not fill (expired, cancelled by the broker, refused for a rate limit) is placed again at the prices of the quote the box was entered on, by the executioner at once, with no new quote. A sale still waits for the leg that covers it, and two legs of one strike never work together. Paper uses the same rule."
                value={execution.retry_attempts ?? 0}
                min={0}
                max={MAX_RETRY_ATTEMPTS}
                onChange={(retry_attempts) => set({ retry_attempts })}
              />
              <NumberField
                label="re-quotes"
                hint="Once a box's retries are spent, how many fresh Dhan quotes it may take. At each, the box is tried again at the new prices while it still clears the entry gate and the retry share; with the gate gone, it is finished only if that beats unwinding and keeps the rewind share of its expected net, and is otherwise rewound. Each re-quote starts its own try and retries. 0 rewinds a box once its retries are spent."
                value={execution.requote_attempts ?? 0}
                min={0}
                max={MAX_REQUOTE_ATTEMPTS}
                onChange={(requote_attempts) => set({ requote_attempts })}
              />
              <NumberField
                label="order stream tail"
                hint="The broker's order update socket opens when a live box starts placing legs and stays open while any tracked order works. After the last one ends it stays open this long, and a late update for a tracked order restarts the wait, so a straggling fill is still heard. Another box in flight keeps the same socket. Paper never opens it."
                unit="ms"
                value={execution.order_stream_tail_ms ?? 0}
                min={MIN_ORDER_STREAM_TAIL_MS}
                max={MAX_ORDER_STREAM_TAIL_MS}
                onChange={(order_stream_tail_ms) => set({ order_stream_tail_ms })}
              />
            </Group>
            <Toggle
              label="box versus broker delta"
              hint="Reconcile this engine's view of a box against the broker's positions. Only meaningful once orders are live."
              value={execution.box_versus_broker_delta}
              onChange={(box_versus_broker_delta) => set({ box_versus_broker_delta })}
              disabled={!live}
              reason={live ? undefined : "live trading is off, so there is nothing to reconcile against"}
            />
          </>
        );
      }}
    </ControlPanel>
  );
});

export const TradingDayControls = memo(function TradingDayControls() {
  return (
    <ControlPanel title="The trading day">
      {({ execution, setExecution: set }) => {
        const lead = CLOSE_MINUTE - execution.close_by_ist_minute;
        const entriesStop = execution.entries_stop_ist_minute ?? execution.close_by_ist_minute;
        return (
          <>
            <Choice<"close" | "carry">
              label="at close-by"
              hint="One of the two, never both. Close every box: from the close-by time every open box is closed, so the book is flat before the session ends. Carry overnight: from the close-by time only a box expiring today is closed, and the rest are held into the next session's journal, never past their expiry. Entries stop at close-by either way, and a kill or a manual stop still closes everything."
              value={execution.carry_overnight ? "carry" : "close"}
              options={[
                { value: "close", label: "close every box" },
                {
                  value: "carry",
                  label: "carry overnight",
                  unavailable:
                    execution.product === "intraday"
                      ? "Dhan squares intraday positions off the same day, so an intraday box cannot be carried"
                      : undefined,
                },
              ]}
              onChange={(chosen) => set({ carry_overnight: chosen === "carry" })}
            />
            <TimeField
              label="entries stop"
              hint="No new box is proposed from this time. A box already open keeps its retries, rewinds, unwinds and exits on their merits until the close-by. It must fall at or before the close-by; a profile saved without it stops entries at its close-by."
              minute={entriesStop}
              onChange={(entries_stop_ist_minute) => set({ entries_stop_ist_minute })}
            />
            {entriesStop > execution.close_by_ist_minute ? (
              <p className="error">after the close-by, which the engine will refuse</p>
            ) : null}
            <TimeField
              label="close by"
              hint="From this time the choice above applies: every box is closed, or only those expiring today, at limits on Dhan's quote. Entries have stopped by then, at the entry stop or at 15:20 if that comes first. An intraday profile must be flat five minutes before 15:25, when Dhan starts squaring intraday positions off."
              minute={execution.close_by_ist_minute}
              onChange={(close_by_ist_minute) => set({ close_by_ist_minute })}
            />
            <p className={lead < MIN_ENTRY_STOP_LEAD_MINUTES ? "error" : "muted"}>
              {execution.close_by_ist_minute < OPEN_MINUTE
                ? "before the market opens, which the engine will refuse"
                : `${lead} minutes before the close; at least ${MIN_ENTRY_STOP_LEAD_MINUTES} are required`}
            </p>
          </>
        );
      }}
    </ControlPanel>
  );
});
