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

export interface Spread {
  p50: number | null;
  p99: number | null;
  worst: number | null;
  samples: number;
}

export interface Lead {
  p50: number | null;
  p90: number | null;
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

export interface CategoryRow {
  category: string;
  per_second: number;
  granted_today: number;
  busiest_second: number;
  throttled_today: number;
  last_throttled_at_ms: number | null;
  pauses: boolean;
}

export interface LimitsView {
  trading_day: string;
  rows: LimitRow[];
  order_polls: Metric<number>;
  total_polls: Metric<number>;
  orders_busiest_second: number;
  categories: CategoryRow[];
  throttle_pause: string;
  telegram_failure: string | null;
}

export interface MetricsView {
  latency: LatencyView;
  limits: LimitsView;
}
