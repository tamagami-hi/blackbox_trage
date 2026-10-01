import type {
  FeedView,
  MarketDataView,
  Measurement,
  MetricsView,
  SocketBudgetView,
} from "../../src/types/api";

export function marketData(
  overrides: Partial<MarketDataView> = {},
): MarketDataView {
  return {
    generation: 1,
    messages_sent: 51,
    contracts_live: 4730,
    depth_live: 4730,
    updated_last_second: 4901,
    updates_last_second: 6200,
    updates_this_tick: 7,
    sweep_seen: 4100,
    sweeps_completed: 12,
    activity: { age_ms: 2_400, missing: 0, tracked: 4945 },
    books: { age_ms: 3_100, missing: 0, tracked: 4730 },
    spot_quotes: { age_ms: 900, missing: 0, tracked: 215 },
    packets: 18_402,
    unsupported: 0,
    unrouted: 0,
    malformed: 0,
    length_mismatch: 0,
    depth_unordered: 0,
    negative_quantity: 0,
    ...overrides,
  };
}

export function socketBudget(
  overrides: Partial<SocketBudgetView> = {},
): SocketBudgetView {
  return {
    ceiling: 5,
    counted: 2,
    held_millis: 40_000,
    held_evidence: "dhan-ping-timeout-40s-documented-unverified",
    rows: [
      { socket: "main feed", standing: "open", held_ms_left: null, counts: 1 },
      { socket: "order update", standing: "open", held_ms_left: null, counts: 1 },
    ],
    ...overrides,
  };
}

export function feed(overrides: Partial<FeedView> = {}): FeedView {
  return {
    connected: true,
    connects: 1,
    disconnects: 0,
    lost_at_ms: null,
    recoveries: 0,
    last_recovery_ms: null,
    slowest_recovery_ms: null,
    retrying: false,
    frames: 12,
    bytes: 1620,
    last_frame_at_ms: 1_700_000_000_500,
    subscribed: 4945,
    market_data: marketData(),
    sockets: socketBudget(),
    postbacks_stored: 0,
    postbacks_rejected: 0,
    postbacks_failed: 0,
    ...overrides,
  };
}

export function measurement(label: string, overrides: Partial<Measurement> = {}): Measurement {
  return {
    label,
    last: { value: null, capability: "built" },
    p50: { value: null, capability: "built" },
    p95: { value: null, capability: "built" },
    p99: { value: null, capability: "built" },
    max: { value: null, capability: "built" },
    samples: 0,
    ...overrides,
  };
}

const NOT_BUILT = { value: null, capability: "not_built" } as const;

export function metrics(overrides: Partial<MetricsView> = {}): MetricsView {
  return {
    latency: {
      sweep_interval: measurement("every instrument updated once"),
      frame_interval: measurement("frame arrival interval"),
      selector_pass: measurement("selector pass"),
      margin_sweep: measurement("full sweep"),
      margin_call: measurement("one box round trip"),
      quote_call: measurement("Dhan's quote round trip"),
      quote_call_with_spots: measurement("Dhan's quote round trip, spots riding"),
      universe_scan: measurement("evaluation pass"),
      order_dispatch: measurement("leg dispatch"),
      order_acknowledged: measurement("leg acknowledgement"),
      order_first_fill: measurement("leg first fill"),
      order_final_fill: measurement("leg final fill"),
      backend: measurement("command round trip"),
      tick_to_signal: measurement("tick to signal"),
      tick_to_established: measurement("tick to established"),
    },
    limits: {
      trading_day: "2026-09-21",
      rows: [
        {
          key: "consents",
          label: "login consent generations",
          used: { value: 0, capability: "built" },
          cap: 25,
          window: "per day",
          source: "observed",
          depletes: true,
        },
        {
          key: "instruments_per_message",
          label: "largest subscribe message",
          used: { value: 100, capability: "built" },
          cap: 100,
          window: "per message",
          source: "documented",
          depletes: false,
        },
      ],
      order_polls: NOT_BUILT,
      total_polls: { value: 0, capability: "built" },
      orders_busiest_second: 0,
      categories: [
        { category: "order", per_second: 10, granted_today: 0, busiest_second: 0, throttled_today: 0, last_throttled_at_ms: null, pauses: false },
        { category: "data", per_second: 5, granted_today: 0, busiest_second: 0, throttled_today: 0, last_throttled_at_ms: null, pauses: false },
        { category: "quote", per_second: 1, granted_today: 0, busiest_second: 0, throttled_today: 0, last_throttled_at_ms: null, pauses: true },
        { category: "non-trading", per_second: 20, granted_today: 0, busiest_second: 0, throttled_today: 0, last_throttled_at_ms: null, pauses: true },
      ],
      throttle_pause: "5s, dhan-429-cooldown-undocumented-unverified",
      telegram_failure: null,
    },
    ...overrides,
  };
}
