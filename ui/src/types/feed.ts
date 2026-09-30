import type { Lead, Spread } from "./metrics";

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
  deep_length_mismatch: number;
  deep_unknown_segment: number;
  deep_unsupported: number;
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
  frames: number;
  bytes: number;
  frame_age_ms: number | null;
  quiet: boolean;
  updates_last_second: number;
  last_recovery_ms: number | null;
}

export interface RealTimeView {
  compared: number;
  depth_updates_last_second: number;
  main_updates_last_second: number;
  depth_touches: number;
  main_touches: number;
  matched: number;
  missed_by_depth: number;
  missed_by_main: number;
  lead_us: Lead;
}

export interface DisagreementView {
  security_id: number;
  quote_bid: string | null;
  quote_ask: string | null;
  deep_bid: string | null;
  deep_ask: string | null;
  at_ms: number;
}

export interface GapView {
  p50: string | null;
  p90: string | null;
  samples: number;
}

export interface AtQuoteView {
  compared: number;
  touch_gap: GapView;
  net_gap: GapView;
  deep_age_ms: Lead;
  both_passed: number;
  both_refused: number;
  deep_passed_quote_refused: number;
  deep_refused_quote_passed: number;
  not_comparable: number;
  last_disagreement: DisagreementView | null;
}

export interface DepthLatencyView {
  first_book: Spread;
  connect: Spread;
  frame_gap: Spread;
  decode: Spread;
  apply: Spread;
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
  updates_last_second: number;
  contracts_updated_last_second: number;
  books_live: number;
  books_waiting: number;
  oldest_book_age_ms: number | null;
  last_recovery_ms: number | null;
  latency: DepthLatencyView;
  real_time: RealTimeView;
  at_quote: AtQuoteView;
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
