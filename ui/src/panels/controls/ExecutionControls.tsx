import { memo } from "react";
import { Choice, NumberField, TimeField, Toggle } from "../../components/Field";
import { Group, Panel } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import { useProfile } from "../../stores/profile";
import type {
  ExecutionSettings,
  OrderType,
  ProductKind,
  Validity,
} from "../../types/api";

const MAX_LOT_MULTIPLIER = 100;
const MAX_POSTBACK_WAIT_MS = 60_000;
/** The trading session, so a close-by time cannot be set outside it. */
const OPEN_MINUTE = 9 * 60 + 15;
const CLOSE_MINUTE = 15 * 60 + 30;
const MIN_ENTRY_STOP_LEAD_MINUTES = 5;

export const ExecutionControls = memo(function ExecutionControls() {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);
  const live = useEngine(
    (store) =>
      store.snapshot?.switches?.find((entry) => entry.key === "live_trading")?.value ??
      false,
  );

  if (draft === null) {
    return (
      <Panel title="Execution" span={6} tone="control">
        <p className="muted">no profile is loaded</p>
      </Panel>
    );
  }

  const execution = draft.execution as ExecutionSettings | undefined;
  if (execution === undefined) {
    return (
      <Panel title="Execution" span={6} tone="control">
        <p className="error">this profile carries no execution group</p>
      </Panel>
    );
  }

  const set = (change: Partial<ExecutionSettings>) =>
    edit((held) => ({ ...held, execution: { ...execution, ...change } }));

  const lead = CLOSE_MINUTE - execution.close_by_ist_minute;

  return (
    <Panel title="Execution" span={6} tone="control">
      <Group label="Executioner">
        <NumberField
          label="lot multiplier"
          hint="Quantity is lot size times this. Dhan may or may not publish a separate contract multiplier; anything but 1 there would be silently wrong."
          unit="lots"
          value={execution.lot_multiplier}
          min={1}
          max={MAX_LOT_MULTIPLIER}
          onChange={(lot_multiplier) => set({ lot_multiplier })}
        />
        <Toggle
          label="box versus broker delta"
          hint="Reconcile this engine's view of a box against the broker's positions. Only meaningful once orders are live."
          value={execution.box_versus_broker_delta}
          onChange={(box_versus_broker_delta) => set({ box_versus_broker_delta })}
          disabled={!live}
          reason={live ? undefined : "live trading is off, so there is nothing to reconcile against"}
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

      <Group label="Same-day policy">
        <Toggle
          label="carry overnight"
          hint="210 of 215 underlyings are physically settled, so an overnight box is a delivery obligation forming."
          value={execution.carry_overnight}
          onChange={(carry_overnight) => set({ carry_overnight })}
        />
        <TimeField
          label="close by"
          hint="New entries stop by this time so exits have room. The forced drain runs from 15:20 to 15:30 regardless."
          minute={execution.close_by_ist_minute}
          onChange={(close_by_ist_minute) => set({ close_by_ist_minute })}
        />
        <p className={lead < MIN_ENTRY_STOP_LEAD_MINUTES ? "error" : "muted"}>
          {execution.close_by_ist_minute < OPEN_MINUTE
            ? "before the market opens, which the engine will refuse"
            : `${lead} minutes before the close; at least ${MIN_ENTRY_STOP_LEAD_MINUTES} are required`}
        </p>
      </Group>

      <Group label="Partial handling">
        <Toggle
          label="immediate partial unwind"
          hint="Unwind a partly filled entry at once rather than attempting bounded completion first."
          value={execution.immediate_partial_unwind}
          onChange={(immediate_partial_unwind) => set({ immediate_partial_unwind })}
        />
      </Group>

      <Group label="Broker fallback">
        <Toggle
          label="REST confirmation fallback"
          hint="Poll the order book when a postback does not arrive. Off, an unknown order must block and recover visibly — it may never be read as failed."
          value={execution.rest_confirmation_fallback}
          onChange={(rest_confirmation_fallback) => set({ rest_confirmation_fallback })}
          reason={
            execution.rest_confirmation_fallback
              ? undefined
              : "an unknown order will block rather than be assumed failed"
          }
        />
        <NumberField
          label="postback wait"
          hint="How long to wait for Dhan's postback before falling back."
          unit="ms"
          value={execution.postback_wait_ms}
          min={0}
          max={MAX_POSTBACK_WAIT_MS}
          onChange={(postback_wait_ms) => set({ postback_wait_ms })}
        />
      </Group>

      <Group label="Order">
        <Toggle
          label="buy first"
          hint="All four legs dispatched concurrently with the buys sent first. Not confirmed fills, not sequential acknowledgements."
          value={execution.buy_first_dispatch}
          onChange={(buy_first_dispatch) => set({ buy_first_dispatch })}
        />
        <Choice<OrderType>
          label="order type"
          hint="Entries are limit only: a box earns the spread it walked, and a market fill surrenders exactly that. A drain exit uses a market order, chosen by the engine rather than here."
          value={execution.order_type}
          options={[
            { value: "limit", label: "LIMIT" },
            {
              value: "market",
              label: "MARKET",
              unavailable:
                "refused for entries: the entry gate prices the limit it walked, so a market fill surrenders the only thing the strategy earns",
            },
          ]}
          onChange={(order_type) => set({ order_type })}
        />
        <Choice<Validity>
          label="validity"
          hint="Neither choice guarantees all four legs execute. IOC cancels the unfilled remainder rather than resting it."
          value={execution.validity}
          options={[
            { value: "day", label: "DAY" },
            { value: "ioc", label: "IOC" },
          ]}
          onChange={(validity) => set({ validity })}
        />
      </Group>
    </Panel>
  );
});
