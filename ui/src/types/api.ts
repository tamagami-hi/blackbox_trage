export type Phase =
  | "starting"
  | "authenticating"
  | "auth_failed"
  | "loading_instruments"
  | "instruments_failed"
  | "ready"
  | "feed_connected"
  | "feed_disconnected";

export interface ChainView {
  segment: string;
  symbol: string;
  expiry: string;
  contracts: number;
}

export interface CatalogView {
  spot_instruments: number;
  spot_messages: number;
  option_instruments: number;
  option_messages: number;
  total_instruments: number;
  total_messages: number;
  connections_required: number;
  index_underlyings: number;
  stock_underlyings: number;
  spot_index: number;
  spot_equity: number;
  dropped: string[];
  chains: ChainView[];
}

export interface LoginRequested {
  requested: boolean;
  detail: string;
}

export interface FeedView {
  connected: boolean;
  connects: number;
  disconnects: number;
  frames: number;
  bytes: number;
  last_frame_at_ms: number | null;
  subscribed: number;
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
}

export type EventKind =
  | "phase"
  | "login"
  | "feed"
  | "catalog"
  | "postback"
  | "problem";

export interface EngineEvent {
  at_ms: number;
  kind: EventKind;
  text: string;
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
  login: LoginView;
  events: EngineEvent[];
}

export interface StreamFrame {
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
