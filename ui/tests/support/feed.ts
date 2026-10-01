import type {
  AtQuoteView,
  DepthConnectionView,
  DepthFeedView,
  FeedView,
  MarketDataView,
  Measurement,
  MetricsView,
  RealTimeView,
  SocketBudgetView,
  Spread,
} from "../../src/types/api";

export function spread(overrides: Partial<Spread> = {}): Spread {
  return { p50: null, p99: null, worst: null, samples: 0, ...overrides };
}

export function atQuote(overrides: Partial<AtQuoteView> = {}): AtQuoteView {
  return {
    compared: 0,
    touch_gap: { p50: null, p90: null, samples: 0 },
    net_gap: { p50: null, p90: null, samples: 0 },
    deep_age_ms: { p50: null, p90: null, samples: 0 },
    both_passed: 0,
    both_refused: 0,
    deep_passed_quote_refused: 0,
    deep_refused_quote_passed: 0,
    not_comparable: 0,
    last_disagreement: null,
    ...overrides,
  };
}

export function realTime(overrides: Partial<RealTimeView> = {}): RealTimeView {
  return {
    compared: 0,
    depth_updates_last_second: 0,
    main_updates_last_second: 0,
    depth_touches: 0,
    main_touches: 0,
    matched: 0,
    missed_by_depth: 0,
    missed_by_main: 0,
    lead_us: { p50: null, p90: null, samples: 0 },
    ...overrides,
  };
}

export function depthConnection(
  overrides: Partial<DepthConnectionView> = {},
): DepthConnectionView {
  return {
    open: false,
    instruments: 0,
    connects: 0,
    losses: 0,
    last_error: null,
    frames: 0,
    bytes: 0,
    frame_age_ms: null,
    quiet: false,
    updates_last_second: 0,
    last_recovery_ms: null,
    ...overrides,
  };
}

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
    deep_packets: 0,
    deep_routed: 0,
    deep_unrouted: 0,
    deep_malformed: 0,
    deep_length_mismatch: 0,
    deep_unknown_segment: 0,
    deep_unsupported: 0,
    deep_unordered: 0,
    deep_superseded: 0,
    deep_books: 0,
    ...overrides,
  };
}

export function depthFeed(overrides: Partial<DepthFeedView> = {}): DepthFeedView {
  return {
    ceiling: 4,
    sockets: 2,
    base_sockets: 2,
    next_socket_at: 96,
    max_connections: 4,
    wanted: 0,
    placed: 0,
    frames: 0,
    bytes: 0,
    shed: 0,
    last_shed_code: null,
    last_text: null,
    updates_last_second: 0,
    contracts_updated_last_second: 0,
    books_live: 0,
    books_waiting: 0,
    oldest_book_age_ms: null,
    last_recovery_ms: null,
    latency: {
      first_book: spread(),
      connect: spread(),
      frame_gap: spread(),
      decode: spread(),
      apply: spread(),
    },
    real_time: realTime(),
    at_quote: atQuote(),
    connections: [0, 1, 2, 3].map(() => depthConnection()),
    ...overrides,
  };
}

export function socketBudget(
  overrides: Partial<SocketBudgetView> = {},
): SocketBudgetView {
  return {
    ceiling: 5,
    counted: 5,
    held_millis: 40_000,
    held_evidence: "dhan-ping-timeout-40s-documented-unverified",
    waits: 0,
    gave_way: 0,
    unconfirmed_closes: 0,
    giving_way: [],
    rows: [
      { socket: "main feed", standing: "open", held_ms_left: null, counts: 1 },
      { socket: "20-level depth 0", standing: "open", held_ms_left: null, counts: 1 },
      { socket: "20-level depth 1", standing: "open", held_ms_left: null, counts: 1 },
      { socket: "20-level depth 2", standing: "open", held_ms_left: null, counts: 1 },
      { socket: "20-level depth 3", standing: "closed", held_ms_left: null, counts: 0 },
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
    depth: depthFeed(),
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
