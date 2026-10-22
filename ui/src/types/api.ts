export * from "../box_arbitrage/types/profile";
export * from "../box_arbitrage/types/evaluation";
export * from "../box_arbitrage/types/execution";
export * from "../box_arbitrage/types/trades";
export * from "../box_arbitrage/types/runtime";
export * from "./collector";
export * from "./feed";
export * from "./metrics";
import type { ProfilesView } from "../box_arbitrage/types/profile";
import type { EvaluationView, WatcherView } from "../box_arbitrage/types/evaluation";
import type { CollectorView } from "./collector";
import type { FeedView } from "./feed";
import type { MetricsView } from "./metrics";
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

export interface SessionRow {
  day: string;
  opens_minute: number;
  closes_minute: number;
}

export interface CalendarView {
  holidays: string[];
  sessions: SessionRow[];
  file_holidays: number;
}

export type HelperState =
  | "not_configured"
  | "waiting"
  | "logging_in"
  | "ready"
  | "failed"
  | "refused";

export interface HelperView {
  configured: boolean;
  state: HelperState;
  detail: string;
  client_id: string | null;
  expires_at_ms: number | null;
  attempts_today: number;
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

export type AlgorithmMode = "paper" | "live";

export type AlgorithmEffective = "off" | "paper" | "armed" | "live";

export type AlgorithmPage = "controls" | "telemetry";

export interface AlgorithmView {
  key: string;
  label: string;
  on: boolean;
  mode: AlgorithmMode;
  effective: AlgorithmEffective;
  state: string;
  holds: { paper: number; live: number };
  pnl: { paper: string | null; live: string | null };
  pages: AlgorithmPage[];
  on_refusal: string | null;
  mode_refusal: string | null;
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
  helper: HelperView;
  calendar: CalendarView;
  market: MarketView | null;
  metrics: MetricsView | null;
  switches: SwitchView[];
  algorithms?: AlgorithmView[];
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
  ready: boolean;
  ready_reasons: string[];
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
