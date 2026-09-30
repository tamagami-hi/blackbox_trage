import type { SavedProfile, Tariffs, TariffsView } from "../../types/api";

const CLOSE_BY_IST_MINUTE = 15 * 60;
const HEARTBEAT_MS = 50;
const MIN_PAD_PERCENT = 100;
const STARTING_PAD_PERCENT = 120;
const DECIDED_MIN_DAYS_TO_EXPIRY = 1;
const OPERATOR_MINIMUM_HOLD_MS = 2000;
const OPERATOR_DEPTH_PAD_PERCENT = 10;

const RATE_KEYS = [
  "sell_securities_transaction_tax",
  "exchange_transaction",
  "investor_protection_fund",
  "securities_board",
  "buy_stamp_duty",
  "goods_and_services_tax",
] as const;

export function tariffsOf(card: TariffsView): Tariffs | null {
  const rate = (key: string) => card.rows.find((row) => row.key === key)?.micro_percent;
  const rates = RATE_KEYS.map((key) => [key, rate(key)] as const);
  if (rates.some(([, value]) => value === undefined)) {
    return null;
  }
  return {
    brokerage_per_order_paise: card.brokerage_per_order_paise,
    ...Object.fromEntries(rates),
  } as Tariffs;
}

export function starterProfile(tariffs: Tariffs): SavedProfile {
  return {
    selector: {
      band: "one",
      refresh_ms: null,
      min_days_to_expiry: DECIDED_MIN_DAYS_TO_EXPIRY,
    },
    margin: {
      entered_budget_paise: 0,
      authoritative_source: "entered_budget",
      increase_with_realised_profit: false,
      decrease_with_realised_loss: false,
      refresh_seconds: 0,
      pad_percent: STARTING_PAD_PERCENT,
    },
    watcher: {
      heartbeat_ms: HEARTBEAT_MS,
      entry_gate_paise: 0,
      safety_buffer_paise: 0,
      entry_slippage_paise: 0,
      exit_slippage_paise: 0,
      entry_gate_per_unit_paise: 0,
      safety_buffer_per_unit_paise: 0,
      entry_slippage_per_unit_paise: 0,
      exit_slippage_per_unit_paise: 0,
      long_boxes: true,
      short_boxes: true,
      duplication: "highest_expected_net",
      quantity_aware: true,
      depth_pad_percent: OPERATOR_DEPTH_PAD_PERCENT,
      near_percent: null,
      near_linger_ms: null,
      twenty_level_confirmation: false,
      twenty_level_decides: false,
      twenty_level_exits: false,
      quote_before_depth: true,
    },
    execution: {
      box_versus_broker_delta: false,
      lot_multiplier: 1,
      carry_overnight: false,
      close_by_ist_minute: CLOSE_BY_IST_MINUTE,
      entries_stop_ist_minute: null,
      confirmation_poll_percent: null,
      rewind_percent: null,
      order_stream_tail_ms: null,
      retry_percent: null,
      retry_attempts: null,
      buy_first_dispatch: true,
      leg_gap_ms: 0,
      order_type: "limit",
      aggressive_limit_ticks: 0,
      validity: "day",
      product: "margin",
      quote_before_orders: true,
    },
    exits: {
      convergence_floor_paise: 0,
      convergence_percent: 0,
      profit_capture_percent: 0,
      minimum_capture_percent: 0,
      minimum_exit_net_paise: 0,
      minimum_exit_net_per_unit_paise: 0,
      floor: "realisable_net",
      expiry_safety_minutes: 0,
      minimum_hold_ms: OPERATOR_MINIMUM_HOLD_MS,
      exit_depth_cover: null,
      prequote_percent: null,
    },
    tariffs,
  };
}

export function unset(draft: SavedProfile | null): string[] {
  if (draft === null) {
    return [];
  }
  const missing: string[] = [];
  if ((draft.watcher?.entry_gate_paise ?? 0) <= 0) {
    missing.push("entry gate");
  }
  if ((draft.margin?.entered_budget_paise ?? 0) <= 0) {
    missing.push("margin budget");
  }
  if ((draft.exits?.profit_capture_percent ?? 0) <= 0) {
    missing.push("profit capture");
  }
  if ((draft.selector?.refresh_ms ?? 0) <= 0) {
    missing.push("selector refresh");
  }
  const poll = draft.execution?.confirmation_poll_percent ?? null;
  const rewind = draft.execution?.rewind_percent ?? null;
  if (poll === null || rewind === null || rewind >= poll) {
    missing.push("unconfirmed-leg thresholds");
  }
  const retry = draft.execution?.retry_percent ?? null;
  const attempts = draft.execution?.retry_attempts ?? null;
  if (retry === null || attempts === null || poll === null || retry <= poll) {
    missing.push("failed-leg retry");
  }
  if ((draft.execution?.order_stream_tail_ms ?? 0) <= 0) {
    missing.push("order stream tail");
  }
  if ((draft.margin?.pad_percent ?? 0) < MIN_PAD_PERCENT) {
    missing.push("margin pad");
  }
  return missing;
}
