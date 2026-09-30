export interface TariffRowView {
  key: string;
  label: string;
  micro_percent: number;
  percent: string;
  basis: string;
  source: string;
}

export interface TariffsView {
  version: string;
  brokerage_per_order: string;
  brokerage_per_order_paise: number;
  rows: TariffRowView[];
}

export interface ProfilesView {
  names: string[];
  active_name: string | null;
  last_used: string | null;
  active_revision: number | null;
  saved_revision: number | null;
  applied_at_ms: number | null;
  tariffs: TariffsView | null;
  active_profile: SavedProfile | null;
  published_card: TariffsView;
}

export interface Tariffs {
  brokerage_per_order_paise: number;
  sell_securities_transaction_tax: number;
  exchange_transaction: number;
  investor_protection_fund: number;
  securities_board: number;
  buy_stamp_duty: number;
  goods_and_services_tax: number;
}

export type Band = "one" | "two" | "three";
export type MarginSource = "entered_budget" | "account_margin";
export type Duplication = "multiple_per_underlying" | "highest_expected_net";
export type OrderType = "limit" | "aggressive_limit" | "market";
export type ProductKind = "margin" | "intraday";
export type Validity = "day" | "ioc";
export type ExitFloor = "realisable_net" | "net";

export interface SelectorSettings {
  band: Band;
  refresh_ms: number | null;
  min_days_to_expiry: number;
}

export interface MarginSettings {
  entered_budget_paise: number;
  authoritative_source: MarginSource;
  increase_with_realised_profit: boolean;
  decrease_with_realised_loss: boolean;
  refresh_seconds: number;
  pad_percent: number | null;
}

export interface WatcherSettings {
  heartbeat_ms: number;
  entry_gate_paise: number;
  safety_buffer_paise: number;
  entry_slippage_paise: number;
  exit_slippage_paise: number;
  entry_gate_per_unit_paise: number;
  safety_buffer_per_unit_paise: number;
  entry_slippage_per_unit_paise: number;
  exit_slippage_per_unit_paise: number;
  long_boxes: boolean;
  short_boxes: boolean;
  duplication: Duplication;
  quantity_aware: boolean;
  depth_pad_percent: number;
  near_percent: number | null;
  near_linger_ms: number | null;
  twenty_level_confirmation: boolean;
  twenty_level_decides: boolean;
  twenty_level_exits: boolean;
  quote_before_depth: boolean;
}

export interface ExecutionSettings {
  box_versus_broker_delta: boolean;
  lot_multiplier: number;
  carry_overnight: boolean;
  close_by_ist_minute: number;
  entries_stop_ist_minute: number | null;
  confirmation_poll_percent: number | null;
  rewind_percent: number | null;
  order_stream_tail_ms: number | null;
  retry_percent: number | null;
  retry_attempts: number | null;
  buy_first_dispatch: boolean;
  leg_gap_ms: number;
  order_type: OrderType;
  aggressive_limit_ticks: number;
  validity: Validity;
  product: ProductKind;
  quote_before_orders: boolean;
}

export interface ExitSettings {
  convergence_floor_paise: number;
  convergence_percent: number;
  profit_capture_percent: number;
  minimum_capture_percent: number;
  minimum_exit_net_paise: number;
  minimum_exit_net_per_unit_paise: number;
  floor: ExitFloor;
  expiry_safety_minutes: number;
  minimum_hold_ms: number;
  exit_depth_cover: number | null;
  prequote_percent: number | null;
}

export interface SavedProfile {
  selector?: SelectorSettings;
  margin?: MarginSettings;
  watcher?: WatcherSettings;
  execution?: ExecutionSettings;
  exits?: ExitSettings;
  tariffs?: Tariffs;
  [group: string]: unknown;
}
