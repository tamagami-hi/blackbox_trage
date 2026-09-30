import type {
  BoxMarkView,
  CatalogView,
  CollectorView,
  EngineEvent,
  EvaluationView,
  ExecutionView,
  MarksView,
  ModeDay,
  ModeView,
  OpportunitiesView,
  OpportunityRow,
  WatcherView,
  ProfilesView,
  TariffsView,
  MarketDataView,
  MarketView,
  SwitchKey,
  SwitchView,
  TelegramView,
  Measurement,
  MetricsView,
  Pipeline,
  Stage,
  StageView,
  DepthFeedView,
  SocketBudgetView,
  FeedView,
  LoginView,
  Readiness,
  Snapshot,
  StreamFrame,
  TradeCycle,
  TradeDay,
  RuntimeEdgeView,
  RuntimeNode,
  RuntimeNodeView,
  RuntimeView,
} from "../../src/types/api";

export function catalog(overrides: Partial<CatalogView> = {}): CatalogView {
  return {
    spot_instruments: 215,
    index_underlyings: 5,
    stock_underlyings: 210,
    spot_index: 5,
    spot_equity: 210,
    dropped: ["NSE_FNO ORPHANIDX"],
    strikes_per_side: 5,
    band_ladders: 215,
    band_legs: 4730,
    band_subscribed: 4730,
    planned_total: 4945,
    planned_messages: 51,
    planned_connections: 1,
    planned_spare: 55,
    per_connection: 5000,
    max_connections: 5,
    ...overrides,
  };
}

export function evaluation(
  overrides: Partial<EvaluationView> = {},
): EvaluationView {
  return {
    captures: 0,
    deferred_captures: 0,
    full_copies: 0,
    buffer_allocations: 0,
    buffer_reclamations: 0,
    idle_buffers: 0,
    sequence: 0,
    copied_contracts: 0,
    tracked_contracts: 0,
    capture_us: 0,
    newest_update_age_us: null,
    frame_interval_p50_us: null,
    band: "unconfigured",
    selector_rebuilds: 0,
    recentres: 0,
    eligible_underlyings: 0,
    incomplete_windows: 0,
    unpriced_underlyings: 0,
    pairs: 0,
    eligible_strikes: 0,
    excluded_strikes: 0,
    ...overrides,
  };
}

export function tariffsView(
  overrides: Partial<TariffsView> = {},
): TariffsView {
  return {
    version: "tariff-0000000000000000",
    brokerage_per_order: "20.00",
    brokerage_per_order_paise: 2_000,
    rows: [
      {
        key: "sell_securities_transaction_tax",
        label: "securities transaction tax",
        micro_percent: 150_000,
        percent: "0.15",
        basis: "premium turnover, sell legs only",
        source: "NSE / Finance Act 2026, effective 2026-04-01",
      },
      {
        key: "goods_and_services_tax",
        label: "GST",
        micro_percent: 18_000_000,
        percent: "18",
        basis: "brokerage + exchange + SEBI",
        source: "GST Council",
      },
    ],
    ...overrides,
  };
}

export function profilesView(
  overrides: Partial<ProfilesView> = {},
): ProfilesView {
  return {
    names: [],
    active_name: null,
    last_used: null,
    active_revision: null,
    saved_revision: null,
    applied_at_ms: null,
    tariffs: null,
    active_profile: null,
    published_card: tariffsView(),
    ...overrides,
  };
}

export function boxMark(overrides: Partial<BoxMarkView> = {}): BoxMarkView {
  return {
    intent: "2026-09-24-000001",
    mode: "paper",
    opened_at_ms: 1_790_000_000_000,
    held_ms: 60_000,
    book_age_ms: 120,
    book: "5-level feed",
    net_pnl: "1288.50",
    realisable_net: "1188.50",
    remaining_edge: "420.00",
    closing_credit: "49600.00",
    exit_charge_estimate: "235.18",
    profit_target: "900.00",
    gap_to_target: "-288.50",
    convergence_threshold: "320.00",
    minimum_exit_net: "100.00",
    unpriced_reason: null,
    ...overrides,
  };
}

export function marksView(overrides: Partial<MarksView> = {}): MarksView {
  return {
    priced: 0,
    unpriced: 0,
    unrealised: { paper: "0.00", live: "0.00" },
    rows: [],
    ...overrides,
  };
}

export function watcherView(overrides: Partial<WatcherView> = {}): WatcherView {
  return {
    configured: false,
    unconfigured_reason: "BLACKBOX_SCAN_BAND is unset, so no box is evaluated",
    authorising_arm: "unconfigured",
    heartbeat_ms: 50,
    evaluations: 0,
    coalesced: 0,
    heartbeats: 0,
    last_sequence: 0,
    last_scan_us: 0,
    newest_update_age_us: null,
    proposals: 0,
    touch_evaluated: 0,
    touch_qualified: 0,
    touch_unpriced: 0,
    touch_best_net: null,
    depth_evaluated: 0,
    depth_qualified: 0,
    depth_unpriced: 0,
    depth_best_net: null,
    open_boxes: 0,
    exit_signals: 0,
    generation: 0,
    admitted: 0,
    margin_unknown: 0,
    margin_pending: 0,
    insufficient_headroom: 0,
    exact_above_headroom: 0,
    entries_stopped: false,
    entries_stopped_reason: null,
    skipped_stopped: 0,
    entries_drained: 0,
    run_state: "running",
    run_state_detail: null,
    margin_keys: 0,
    margin_measured: 0,
    margin_stale: 0,
    margin_failed: 0,
    margin_unmeasured: 0,
    margin_oldest_ms: null,
    margin_last_failure: null,
    committed_reservations: 0,
    base_budget: "0.00",
    effective_budget: "0.00",
    authoritative_budget: null,
    committed_margin: "0.00",
    reserved_this_pass: "0.00",
    in_flight_entries: 0,
    in_flight_exits: 0,
    in_flight_unwinds: 0,
    in_flight_margin: "0.00",
    duplicate_in_flight: 0,
    duplicate_underlying_held: 0,
    duplicate_pair_taken: 0,
    duplicate_refuted: 0,
    exits_held: 0,
    exits_refuted: 0,
    depth_thinned: 0,
    deep_passed: 0,
    deep_awaiting: 0,
    deep_short: 0,
    depth_pad_percent: 10,
    minimum_hold_ms: 2000,
    exits_waiting_hold: 0,
    exits_deferred_by_hold: 0,
    commands_dropped: 0,
    past_close_by: false,
    past_entries_stop: false,
    held_overnight: 0,
    expiring_open: 0,
    entries_after_entry_stop: 0,
    revision: 2,
    budget_since_ms: 1_790_000_000_000,
    budget_realised_gains: "0.00",
    budget_realised_losses: "0.00",
    proposals_detail: [],
    exits_detail: [],
    marks: marksView(),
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
    connections: [0, 1, 2, 3].map(() => ({
      open: false,
      instruments: 0,
      connects: 0,
      losses: 0,
      last_error: null,
    })),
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

export function login(overrides: Partial<LoginView> = {}): LoginView {
  return {
    pending: false,
    totp_configured: true,
    browser_configured: true,
    window: "08:00-08:30 IST",
    waiting_for_window: null,
    consent_url: null,
    requested_at_ms: null,
    completed_at_ms: 1_700_000_000_000,
    attempts: 1,
    failures: 0,
    last_error: null,
    cached_session: null,
    ...overrides,
  };
}

export function engineEvent(overrides: Partial<EngineEvent> = {}): EngineEvent {
  return {
    at_ms: 1_700_000_000_500,
    kind: "phase",
    severity: "info",
    text: "feed connected",
    ...overrides,
  };
}

export function market(overrides: Partial<MarketView> = {}): MarketView {
  return {
    state: "open",
    state_label: "open",
    tradeable: true,
    login_window: "08:00-08:30 IST",
    market_session: "09:15-15:40 IST",
    engine_stops_at: "15:30 IST",
    feed_closes_at: "15:43 IST",
    until_feed_close: "5h 43m",
    feed_window_open: true,
    resets_at: "15:45 IST",
    next_trading_day: "2026-09-21 (Monday)",
    until_next_session: "0m 00s",
    holidays_configured: 0,
    ...overrides,
  };
}

const STAGE_LABELS: Record<Stage, string> = {
  auto_login: "auto login",
  authenticate: "authenticate",
  token_cache: "token cache",
  instrument_download: "instrument download",
  instrument_parse: "instrument parse",
  spot_master_list: "spot master list",
  spot_prices: "spot prices",
  atm_band: "ATM band",
  option_subscribe: "option subscribe",
  trading_engine: "trading engine",
};

export function stage(id: Stage, overrides: Partial<StageView> = {}): StageView {
  return {
    id,
    label: STAGE_LABELS[id],
    status: "idle",
    started_at_ms: null,
    finished_at_ms: null,
    duration_ms: null,
    attempts: 0,
    detail: "",
    ...overrides,
  };
}

export function pipeline(overrides: Partial<Pipeline> = {}): Pipeline {
  return {
    stages: (Object.keys(STAGE_LABELS) as Stage[]).map((id) => stage(id)),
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
      throttled: [
        { category: "order", today: 0, pauses: false },
        { category: "data", today: 0, pauses: false },
        { category: "quote", today: 0, pauses: true },
        { category: "non-trading", today: 0, pauses: true },
      ],
      throttle_pause: "5s, dhan-429-cooldown-undocumented-unverified",
      telegram_failure: null,
    },
    ...overrides,
  };
}

const SWITCH_LABELS: Record<SwitchKey, string> = {
  engine_run: "engine run",
  engine_auto_start: "engine auto start",
  broker_automated_login: "broker automated login",
  telegram_updates: "telegram message updates",
  live_trading: "live trading",
  kill_switch: "kill switch",
};

const AVAILABLE = new Set<SwitchKey>([
  "engine_run",
  "engine_auto_start",
  "telegram_updates",
  "kill_switch",
]);

export function toggle(key: SwitchKey, overrides: Partial<SwitchView> = {}): SwitchView {
  return {
    key,
    label: SWITCH_LABELS[key],
    description: `what ${SWITCH_LABELS[key]} does`,
    value: false,
    available: AVAILABLE.has(key),
    deactivated: false,
    reason: "",
    ...overrides,
  };
}

export function telegramView(overrides: Partial<TelegramView> = {}): TelegramView {
  return {
    console_master: true,
    operator_configured: true,
    code_enrolled: false,
    ...overrides,
  };
}

export function switches(): SwitchView[] {
  return (Object.keys(SWITCH_LABELS) as SwitchKey[]).map((key) => toggle(key));
}

export function modeView(overrides: Partial<ModeView> = {}): ModeView {
  return {
    sent: 0,
    established: 0,
    settled: 0,
    aborted: 0,
    unwound: 0,
    open: 0,
    realised_gains: "0.00",
    realised_losses: "0.00",
    realised_net: "0.00",
    ...overrides,
  };
}

export function executionView(overrides: Partial<ExecutionView> = {}): ExecutionView {
  return {
    recovered: true,
    recovery_failed: null,
    mode: "paper",
    day: "2026-09-17",
    journal_records: 0,
    torn_tail: null,
    discarded_bytes: 0,
    committed_margin: "0.00",
    paper: modeView(),
    live: modeView(),
    entries_accepted: 0,
    entries_established: 0,
    entries_aborted: 0,
    entries_missed: 0,
    fastest_round_trip_ms: null,
    entries_refused_duplicate: 0,
    entries_refused_exact_margin: 0,
    entries_refused_quote: 0,
    entries_unquoted: 0,
    entries_margin_unmeasured: 0,
    exits_refused_quote: 0,
    exits_unquoted: 0,
    exits_accepted: 0,
    exits_settled: 0,
    exits_refused_unknown: 0,
    exits_requested: 0,
    exits_refused_request: 0,
    unwinds_requested: 0,
    unwinds_accepted: 0,
    unwinds_flattened: 0,
    unwinds_refused_unknown: 0,
    commands_refused_stopped: 0,
    entries_refused_draining: 0,
    commands_refused_order_day: 0,
    orders_today: 0,
    orders_busiest_second: 0,
    failures: 0,
    open_boxes: 0,
    unresolved_boxes: 0,
    awaiting_unwind: 0,
    broker_updates: 0,
    broker_updates_unmatched: 0,
    broker_conflicts: 0,
    status_reads: 0,
    rewinds: 0,
    rewinds_fail_safe: 0,
    retries: 0,
    retries_stale: 0,
    retries_wound_down: 0,
    retries_paused: 0,
    open: [],
    unresolved: [],
    residual: [],
    exit_requested: [],
    funds: {
      source: "",
      available: null,
      utilised: null,
      sod_limit: null,
      collateral: null,
      receivable: null,
      blocked_payout: null,
      withdrawable: null,
      held_at_reconciliation: null,
      authoritative: null,
      reconciled_at_ms: null,
      failure: null,
      reads: 0,
    },
    ...overrides,
  };
}

const RUNTIME_LABELS: Record<RuntimeNode, string> = {
  feed: "Feed",
  selector: "Selector",
  margin_sense: "Margin Sense",
  watcher: "Watcher",
  executioner: "Executioner",
  broker: "Dhan Broker",
  collector: "Collector",
  database: "PostgreSQL",
  telegram: "Telegram",
  session: "Session",
};

export function runtimeNode(
  node: RuntimeNode,
  overrides: Partial<RuntimeNodeView> = {},
): RuntimeNodeView {
  return {
    node,
    label: RUNTIME_LABELS[node],
    state: node === "broker" || node === "collector" ? "not_built" : "active",
    reason: `${RUNTIME_LABELS[node]} reason`,
    facts: [["fact", `${node} value`]],
    ...overrides,
  };
}

export function runtimeEdge(
  from: RuntimeNode,
  to: RuntimeNode,
  count: number | null,
): RuntimeEdgeView {
  return { from, to, carries: `${from} to ${to}`, count };
}

export function runtimeView(overrides: Partial<RuntimeView> = {}): RuntimeView {
  return {
    mode: "paper",
    nodes: (Object.keys(RUNTIME_LABELS) as RuntimeNode[]).map((node) => runtimeNode(node)),
    edges: [
      runtimeEdge("feed", "selector", 10),
      runtimeEdge("selector", "watcher", 5),
      runtimeEdge("margin_sense", "watcher", null),
      runtimeEdge("watcher", "selector", 0),
      runtimeEdge("watcher", "executioner", 0),
      runtimeEdge("executioner", "watcher", 0),
      runtimeEdge("executioner", "broker", null),
      runtimeEdge("executioner", "collector", null),
      runtimeEdge("collector", "database", null),
    ],
    ...overrides,
  };
}

export function collectorView(overrides: Partial<CollectorView> = {}): CollectorView {
  return {
    runs: 1,
    day: "2026-09-17",
    database_configured: true,
    journal_records: 0,
    projected_records: 0,
    projections: 1,
    rows_written: 0,
    projected_at_ms: 1_700_000_000_000,
    projection_error: null,
    notified_seq: 0,
    notices_sent: 0,
    notice_error: null,
    ...overrides,
  };
}

export function opportunityRow(
  overrides: Partial<OpportunityRow> = {},
): OpportunityRow {
  return {
    symbol: "NIFTY",
    expiry: "2026-09-29",
    best_box: "24500.00/24550.00",
    direction: "long",
    quantity: 75,
    expected_net: "1288.50",
    gross_edge: "2362.50",
    margin_required: "45000.00",
    qualified: 3,
    qualifying_since_ms: 1_790_000_000_000,
    share_of_gate_percent: 184,
    status: "proposed",
    ...overrides,
  };
}

export function opportunitiesView(
  overrides: Partial<OpportunitiesView> = {},
): OpportunitiesView {
  return {
    qualifying: 0,
    near: 0,
    pass_at_ms: 0,
    empty_reason: null,
    rows: [],
    ...overrides,
  };
}

export function snapshot(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    version: "0.1.0",
    profile: "release",
    sequence: 1,
    phase: "feed_connected",
    phase_label: "feed connected",
    detail: "",
    started_at_ms: 1_700_000_000_000,
    updated_at_ms: 1_700_000_000_500,
    uptime_seconds: 1,
    as_of: "2026-09-17",
    catalog: catalog(),
    feed: feed(),
    evaluation: evaluation(),
    watcher: watcherView(),
    missed: { distinct: 0, recent: [] },
    opportunities: opportunitiesView(),
    execution: executionView(),
    collector: collectorView(),
    charges: null,
    profiles_view: profilesView(),
    login: login(),
    market: market(),
    metrics: metrics(),
    switches: switches(),
    telegram: telegramView(),
    storage: {
      activity_journal: true,
      database: "ready",
      database_label: "ready",
    },
    runtime: runtimeView(),
    pipeline: pipeline(),
    events: [engineEvent()],
    ...overrides,
  };
}

export function frame(overrides: Partial<StreamFrame> = {}): StreamFrame {
  return {
    published: 1,
    sequence: 1,
    published_at_ms: 1_700_000_000_500,
    feed_age_ms: 40,
    feed_silence_limit_ms: 40_000,
    publish_interval_ms: 250,
    heartbeat_ms: 1_000,
    state: snapshot(),
    ...overrides,
  };
}

export function readiness(overrides: Partial<Readiness> = {}): Readiness {
  return {
    ready: true,
    phase: "feed connected",
    detail: "",
    reasons: [],
    catalog_loaded: true,
    instruments: 3171,
    feed_connected: true,
    feed_age_ms: 40,
    ...overrides,
  };
}

export function tradeCycle(overrides: Partial<TradeCycle> = {}): TradeCycle {
  return {
    intent: "2026-09-24-000001",
    box_key: "NIFTY-2026-09-29-24500-24550-long",
    mode: "paper",
    symbol: "NIFTY",
    expiry: "2026-09-29",
    direction: "long",
    lower_strike: "24500.00",
    upper_strike: "24550.00",
    quantity_units: 75,
    state: "closed",
    opened_at_ms: 1_790_000_000_000,
    established_at_ms: 1_790_000_000_040,
    closed_at_ms: 1_790_000_060_000,
    expected_net: "1288.50",
    gross_edge: "2362.50",
    margin: "45000.00",
    margin_basis: "estimated",
    rate_card_version: "tariff-ee140ecffdc648e4",
    profile_revision: 2,
    exit_reason: "EDGE_CONVERGED",
    realised_net: "1676.01",
    entry_charges: "164.61",
    exit_charges: "235.18",
    detail: null,
    orders: [
      {
        phase: "entry",
        role: "K1 CE",
        side: "buy",
        security_id: 90_001,
        limit: "351.00",
        quantity_units: 75,
        correlation: "2026-09-24-000001-e0",
        broker_ref: "paper-0",
        dispatched_at_ms: 1_790_000_000_010,
        acknowledged_at_ms: 1_790_000_000_020,
        filled_units: 75,
        average_price: "351.00",
        fills: 1,
        status: "filled",
        rejection: null,
      },
    ],
    steps: [
      { seq: 1, at_ms: 1_790_000_000_000, kind: "entry_intent", detail: "long NIFTY entry" },
      { seq: 2, at_ms: 1_790_000_060_000, kind: "settled", detail: "settled on EDGE_CONVERGED" },
    ],
    ...overrides,
  };
}

export function emptyModeDay(): ModeDay {
  return {
    settled: 0,
    aborted: 0,
    unwound: 0,
    realised: { gains: "0.00", losses: "0.00", net: "0.00" },
  };
}

export function tradeDay(overrides: Partial<TradeDay> = {}): TradeDay {
  return {
    day: "2026-09-24",
    days: ["2026-09-24", "2026-09-23"],
    journal_records: 2,
    torn_tail: null,
    damage: null,
    cycles: [tradeCycle()],
    realised: {
      paper: { gains: "1676.01", losses: "0.00", net: "1676.01" },
      live: { gains: "0.00", losses: "0.00", net: "0.00" },
    },
    all_time: {
      days: 2,
      first_day: "2026-09-23",
      paper: {
        boxes: 2,
        established: 1,
        settled: 1,
        aborted: 1,
        unwound: 0,
        realised: { gains: "1676.01", losses: "0.00", net: "1676.01" },
      },
      live: {
        boxes: 1,
        established: 1,
        settled: 1,
        aborted: 0,
        unwound: 0,
        realised: { gains: "1300.00", losses: "450.00", net: "850.00" },
      },
      by_day: [
        {
          day: "2026-09-24",
          paper: {
            settled: 1,
            aborted: 0,
            unwound: 0,
            realised: { gains: "1676.01", losses: "0.00", net: "1676.01" },
          },
          live: emptyModeDay(),
        },
        {
          day: "2026-09-23",
          paper: { ...emptyModeDay(), aborted: 1 },
          live: {
            settled: 1,
            aborted: 0,
            unwound: 0,
            realised: { gains: "1300.00", losses: "450.00", net: "850.00" },
          },
        },
      ],
      unreadable: [],
    },
    postbacks: { total: 0, unreadable: 0, rows: [] },
    ...overrides,
  };
}
