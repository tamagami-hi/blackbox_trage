export type Phase =
  | "starting"
  | "authenticating"
  | "auth_failed"
  | "loading_instruments"
  | "instruments_failed"
  | "ready"
  | "feed_connected"
  | "feed_disconnected"
  | "reset"
  | "halted";

export interface CatalogView {
  spot_instruments: number;
  spot_messages: number;
  index_underlyings: number;
  stock_underlyings: number;
  spot_index: number;
  spot_equity: number;
  dropped: string[];
  band_ladders: number;
  band_legs: number;
  band_subscribed: number;
  planned_total: number;
  planned_messages: number;
  planned_connections: number;
  planned_spare: number;
  per_connection: number;
  max_connections: number;
}

export interface LoginRequested {
  requested: boolean;
  detail: string;
}

export interface StalenessView {
  age_ms: number | null;
  missing: number;
  tracked: number;
}

export interface MarketDataView {
  generation: number;
  messages_sent: number;
  spots_live: number;
  contracts_live: number;
  depth_live: number;
  updated_last_second: number;
  updates_last_second: number;
  updates_this_tick: number;
  sweep_seen: number;
  sweeps_completed: number;
  activity: StalenessView;
  books: StalenessView;
  spot_quotes: StalenessView;
  packets: number;
  unsupported: number;
  unrouted: number;
  malformed: number;
  depth_unordered: number;
  negative_quantity: number;
  length_mismatch: number;
}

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
  contract_note_verified: boolean;
}

export interface ProfilesView {
  names: string[];
  active_name: string | null;
  active_revision: number | null;
  saved_revision: number | null;
  applied_at_ms: number | null;
  tariffs: TariffsView | null;
}

/** Every rate an operator may edit, in the units the profile stores. */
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
export type OrderType = "limit" | "market";
export type ProductKind = "margin" | "intraday";
export type Validity = "day" | "ioc";
export type ExitFloor = "realisable_net" | "net";

export interface SelectorSettings {
  band: Band;
}

export interface MarginSettings {
  entered_budget_paise: number;
  authoritative_source: MarginSource;
  increase_with_realised_profit: boolean;
  decrease_with_realised_loss: boolean;
}

export interface WatcherSettings {
  heartbeat_ms: number;
  entry_gate_paise: number;
  safety_buffer_paise: number;
  entry_slippage_paise: number;
  exit_slippage_paise: number;
  long_boxes: boolean;
  short_boxes: boolean;
  duplication: Duplication;
  quantity_aware: boolean;
}

export interface ExecutionSettings {
  box_versus_broker_delta: boolean;
  lot_multiplier: number;
  carry_overnight: boolean;
  close_by_ist_minute: number;
  immediate_partial_unwind: boolean;
  rest_confirmation_fallback: boolean;
  postback_wait_ms: number;
  buy_first_dispatch: boolean;
  order_type: OrderType;
  validity: Validity;
  product: ProductKind;
}

export interface ExitSettings {
  convergence_floor_paise: number;
  convergence_percent: number;
  profit_capture_percent: number;
  minimum_capture_percent: number;
  minimum_exit_net_paise: number;
  floor: ExitFloor;
  expiry_safety_minutes: number;
}

/**
 * The profile as the engine stores it.
 *
 * The index signature is deliberate and load-bearing: the console reads a saved
 * profile, replaces the groups it understands and sends the whole thing back, so
 * a group added to the engine but not yet to this build survives the round trip
 * instead of being silently dropped on the next save.
 */
export interface SavedProfile {
  selector?: SelectorSettings;
  margin?: MarginSettings;
  watcher?: WatcherSettings;
  execution?: ExecutionSettings;
  exits?: ExitSettings;
  tariffs?: Tariffs;
  [group: string]: unknown;
}

export interface ProposalView {
  box_id: string;
  direction: string;
  quantity: number;
  gross_edge: string;
  expected_net: string;
  entry_charges: string;
  exit_charge_estimate: string;
  levels_used: number[];
  contract_ids: number[];
  margin_required: string;
  rate_card_version: string;
}

export interface ExitSignalView {
  intent: string;
  reason: string;
  net_pnl: string;
  realisable_net: string;
  remaining_edge: string;
}

export interface WatcherView {
  configured: boolean;
  unconfigured_reason: string | null;
  authorising_arm: string;
  heartbeat_ms: number;
  evaluations: number;
  coalesced: number;
  heartbeats: number;
  last_sequence: number;
  last_scan_us: number;
  newest_update_age_us: number | null;
  proposals: number;
  touch_evaluated: number;
  touch_qualified: number;
  touch_unpriced: number;
  touch_best_net: string | null;
  depth_evaluated: number;
  depth_qualified: number;
  depth_unpriced: number;
  depth_best_net: string | null;
  open_boxes: number;
  exit_signals: number;
  generation: number;
  admitted: number;
  margin_unknown: number;
  margin_pending: number;
  insufficient_headroom: number;
  entries_stopped: boolean;
  entries_stopped_reason: string | null;
  skipped_stopped: number;
  entries_drained: number;
  run_state: "running" | "draining" | "stopped";
  run_state_detail: string | null;
  margin_known: number;
  margin_unknown_cached: number;
  margin_hints: number;
  committed_reservations: number;
  base_budget: string;
  effective_budget: string;
  authoritative_budget: string | null;
  committed_margin: string | null;
  reserved_this_pass: string;
  proposals_detail: ProposalView[];
  exits_detail: ExitSignalView[];
}

export interface EvaluationView {
  captures: number;
  deferred_captures: number;
  full_copies: number;
  buffer_allocations: number;
  buffer_reclamations: number;
  idle_buffers: number;
  sequence: number;
  copied_contracts: number;
  tracked_contracts: number;
  capture_us: number;
  newest_update_age_us: number | null;
  frame_interval_p50_us: number | null;
  band: string;
  selector_rebuilds: number;
  recentres: number;
  eligible_underlyings: number;
  incomplete_windows: number;
  unpriced_underlyings: number;
  pairs: number;
  eligible_strikes: number;
  excluded_strikes: number;
}

export interface FeedView {
  connected: boolean;
  connects: number;
  disconnects: number;
  frames: number;
  bytes: number;
  last_frame_at_ms: number | null;
  subscribed: number;
  market_data: MarketDataView;
  postbacks_stored: number;
  postbacks_rejected: number;
  postbacks_failed: number;
}

export interface LoginView {
  pending: boolean;
  totp_configured: boolean;
  browser_configured: boolean;
  window: string;
  waiting_for_window: string | null;
  consent_url: string | null;
  requested_at_ms: number | null;
  completed_at_ms: number | null;
  attempts: number;
  failures: number;
  last_error: string | null;
  cached_session: CachedSession | null;
}

export interface CachedSession {
  obtained_today: boolean;
  valid_for: string;
  expires_at_ms: number;
}

export type EventKind =
  | "phase"
  | "login"
  | "feed"
  | "catalog"
  | "postback"
  | "problem";

export type ActivitySeverity = "info" | "warn" | "error" | "success" | "message";

export interface EngineEvent {
  at_ms: number;
  kind: EventKind;
  severity: ActivitySeverity;
  text: string;
}

export interface ActivityRecord {
  at_ms: number;
  severity: ActivitySeverity;
  source: string;
  text: string;
}

export type DatabaseHealth = "disabled" | "unreachable" | "ready";

export interface StorageView {
  activity_journal: boolean;
  database: DatabaseHealth;
  database_label: string;
}

export interface ActivityDay {
  days: string[];
  retention_days: number;
  day?: string;
  records?: ActivityRecord[];
}

export type MarketState =
  | "closed_weekend"
  | "closed_holiday"
  | "pre_open"
  | "open"
  | "post_close"
  | "reset"
  | "halted";

export interface MarketView {
  state: MarketState;
  state_label: string;
  tradeable: boolean;
  login_window: string;
  market_session: string;
  feed_closes_at: string;
  until_feed_close: string;
  feed_window_open: boolean;
  resets_at: string;
  next_trading_day: string;
  until_next_session: string;
  holidays_configured: number;
}

export type SwitchKey =
  | "engine_run"
  | "engine_auto_start"
  | "broker_automated_login"
  | "telegram_control"
  | "telegram_updates"
  | "live_trading"
  | "kill_switch";

export interface SwitchView {
  key: SwitchKey;
  label: string;
  description: string;
  value: boolean;
  available: boolean;
  locked: boolean;
  reason: string;
}

export type Capability = "built" | "not_built";

export interface Metric<T> {
  value: T | null;
  capability: Capability;
}

export interface Measurement {
  label: string;
  last: Metric<number>;
  p50: Metric<number>;
  p95: Metric<number>;
  p99: Metric<number>;
  max: Metric<number>;
  samples: number;
}

export interface LatencyView {
  sweep_interval: Measurement;
  frame_interval: Measurement;
  universe_scan: Measurement;
  order_dispatch: Measurement;
  order_acknowledged: Measurement;
  order_first_fill: Measurement;
  order_final_fill: Measurement;
  backend: Measurement;
}

export type LimitSource = "documented" | "observed";

export interface LimitRow {
  key: string;
  label: string;
  used: Metric<number>;
  cap: number;
  window: string;
  source: LimitSource;
  depletes: boolean;
}

export interface LimitsView {
  trading_day: string;
  rows: LimitRow[];
  order_polls: Metric<number>;
  total_polls: Metric<number>;
}

export interface MetricsView {
  latency: LatencyView;
  limits: LimitsView;
}

export type Stage =
  | "auto_login"
  | "authenticate"
  | "token_cache"
  | "instrument_download"
  | "instrument_parse"
  | "spot_master_list"
  | "spot_prices"
  | "atm_band"
  | "option_subscribe"
  | "trading_engine";

export type StageStatus =
  | "idle"
  | "running"
  | "done"
  | "failed"
  | "blocked"
  | "reset"
  | "halted";

export interface StageView {
  id: Stage;
  label: string;
  status: StageStatus;
  started_at_ms: number | null;
  finished_at_ms: number | null;
  duration_ms: number | null;
  attempts: number;
  detail: string;
}

export interface Pipeline {
  stages: StageView[];
}

export interface HeldBoxView {
  intent: string;
  state: string;
  margin_held: string;
  filled_units: number[];
  requested_units: number;
}

export interface ResidualBoxView {
  intent: string;
  residual_units: number[];
  requested: boolean;
}

export interface ExecutionView {
  recovered: boolean;
  recovery_failed: string | null;
  mode: string;
  day: string | null;
  journal_records: number;
  torn_tail: string | null;
  discarded_bytes: number;
  committed_margin: string | null;
  realised_gains: string;
  realised_losses: string;
  entries_accepted: number;
  entries_established: number;
  entries_aborted: number;
  entries_refused_duplicate: number;
  exits_accepted: number;
  exits_settled: number;
  exits_refused_unknown: number;
  unwinds_requested: number;
  unwinds_accepted: number;
  unwinds_flattened: number;
  unwinds_refused_unknown: number;
  commands_refused_stopped: number;
  entries_refused_draining: number;
  commands_refused_live_off: number;
  failures: number;
  open_boxes: number;
  unresolved_boxes: number;
  awaiting_unwind: number;
  open: HeldBoxView[];
  unresolved: HeldBoxView[];
  residual: ResidualBoxView[];
}

export interface Snapshot {
  version: string;
  profile: string;
  sequence: number;
  phase: Phase;
  phase_label: string;
  detail: string;
  started_at_ms: number;
  updated_at_ms: number;
  uptime_seconds: number;
  as_of: string | null;
  catalog: CatalogView | null;
  feed: FeedView;
  evaluation: EvaluationView;
  watcher: WatcherView;
  execution: ExecutionView;
  profiles_view: ProfilesView;
  login: LoginView;
  market: MarketView | null;
  metrics: MetricsView | null;
  switches: SwitchView[];
  storage: StorageView;
  pipeline: Pipeline;
  events: EngineEvent[];
}

export interface StreamFrame {
  published: number;
  sequence: number;
  published_at_ms: number;
  feed_age_ms?: number;
  feed_silence_limit_ms: number;
  publish_interval_ms: number;
  state: Snapshot;
}

export interface Liveness {
  alive: boolean;
  version: string;
  profile: string;
  phase: string;
  uptime_seconds: number;
}

export interface Readiness {
  ready: boolean;
  phase: string;
  detail: string;
  reasons: string[];
  catalog_loaded: boolean;
  instruments: number;
  feed_connected: boolean;
  feed_age_ms: number | null;
}
