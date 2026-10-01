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
}

export interface GapView {
  p50: string | null;
  p90: string | null;
  samples: number;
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
  rows: SocketRow[];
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
  sockets: SocketBudgetView;
  postbacks_stored: number;
  postbacks_rejected: number;
  postbacks_failed: number;
}
