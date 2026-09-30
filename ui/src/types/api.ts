export * from "../box_arbitrage/types/profile";
export * from "../box_arbitrage/types/evaluation";
export * from "../box_arbitrage/types/execution";
export * from "../box_arbitrage/types/trades";
export * from "../box_arbitrage/types/runtime";
export * from "./collector";
import type { ProfilesView } from "../box_arbitrage/types/profile";
import type { EvaluationView, WatcherView } from "../box_arbitrage/types/evaluation";
import type { CollectorView } from "./collector";
import type { ExecutionView } from "../box_arbitrage/types/execution";
import type { RuntimeView } from "../box_arbitrage/types/runtime";
import type { MissedView, OpportunitiesView } from "../box_arbitrage/types/trades";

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
  index_underlyings: number;
  stock_underlyings: number;
  spot_index: number;
  spot_equity: number;
  dropped: string[];
  strikes_per_side: number;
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
  deep_packets: number;
  deep_routed: number;
  deep_unrouted: number;
  deep_malformed: number;
  deep_unordered: number;
  deep_superseded: number;
  deep_books: number;
}

export interface DepthConnectionView {
  open: boolean;
  instruments: number;
  connects: number;
  losses: number;
  last_error: string | null;
}

export interface DepthFeedView {
  ceiling: number;
  sockets: number;
  base_sockets: number;
  next_socket_at: number;
  max_connections: number;
  wanted: number;
  placed: number;
  frames: number;
  bytes: number;
  shed: number;
  last_shed_code: number | null;
  last_text: string | null;
  connections: DepthConnectionView[];
}

export interface SocketRow {
  socket: string;
  standing: "open" | "closed" | "connecting";
  held_ms_left: number | null;
  counts: number;
}

export interface SocketBudgetView {
  ceiling: number;
  counted: number;
  held_millis: number;
  held_evidence: string;
  waits: number;
  gave_way: number;
  unconfirmed_closes: number;
  rows: SocketRow[];
  giving_way: number[];
}

export interface FeedView {
  connected: boolean;
  connects: number;
  disconnects: number;
  lost_at_ms: number | null;
  recoveries: number;
  last_recovery_ms: number | null;
  slowest_recovery_ms: number | null;
  retrying: boolean;
  frames: number;
  bytes: number;
  last_frame_at_ms: number | null;
  subscribed: number;
  market_data: MarketDataView;
  depth: DepthFeedView;
  sockets: SocketBudgetView;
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
  engine_stops_at: string;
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
  | "telegram_updates"
  | "live_trading"
  | "kill_switch";

export interface SwitchView {
  key: SwitchKey;
  label: string;
  description: string;
  value: boolean;
  available: boolean;
  deactivated: boolean;
  reason: string;
}

export interface TelegramView {
  console_master: boolean;
  operator_configured: boolean;
  code_enrolled: boolean;
}

export interface TelegramEnrolment {
  uri: string;
  secret: string;
  svg: string;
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
  selector_pass: Measurement;
  margin_sweep: Measurement;
  margin_call: Measurement;
  quote_call: Measurement;
  quote_call_with_spots: Measurement;
  universe_scan: Measurement;
  order_dispatch: Measurement;
  order_acknowledged: Measurement;
  order_first_fill: Measurement;
  order_final_fill: Measurement;
  backend: Measurement;
  tick_to_signal: Measurement;
  tick_to_established: Measurement;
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

export interface ThrottleRow {
  category: string;
  today: number;
  pauses: boolean;
}

export interface LimitsView {
  trading_day: string;
  rows: LimitRow[];
  order_polls: Metric<number>;
  total_polls: Metric<number>;
  orders_busiest_second: number;
  throttled: ThrottleRow[];
  throttle_pause: string;
  telegram_failure: string | null;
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

export interface HeadCheck {
  head: string;
  engine: string;
  dhan: string;
  difference: string;
  matches: boolean;
  implied: string | null;
}

export interface ChargeCheck {
  day: string;
  checked_at_ms: number;
  live_orders: number;
  orders_compared: number;
  orders_waiting: number;
  heads: HeadCheck[];
  failure: string | null;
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
  missed: MissedView;
  opportunities: OpportunitiesView;
  execution: ExecutionView;
  collector: CollectorView;
  charges: ChargeCheck | null;
  profiles_view: ProfilesView;
  login: LoginView;
  market: MarketView | null;
  metrics: MetricsView | null;
  switches: SwitchView[];
  telegram: TelegramView;
  storage: StorageView;
  runtime: RuntimeView;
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
  heartbeat_ms: number;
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
