import type {
  AlgorithmView,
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
  MarketView,
  SwitchKey,
  SwitchView,
  TelegramView,
  Pipeline,
  Stage,
  StageView,
  HelperView,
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
import { feed, metrics } from "./feed";

export { feed, marketData, measurement, metrics, socketBudget } from "./feed";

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
    sequence: 0,
    band: "unconfigured",
    selector_rebuilds: 0,
    recentres: 0,
    selector_interval_ms: 0,
    selector_cover_ms: 0,
    eligible_underlyings: 0,
    incomplete_windows: 0,
    pairs: 0,
    eligible_strikes: 0,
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
    last_sequence: 0,
    last_scan_us: 0,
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
    generation: 0,
    admitted: 0,
    margin_unknown: 0,
    margin_pending: 0,
    insufficient_headroom: 0,
    exact_above_headroom: 0,
    entries_stopped: false,
    entries_stopped_reason: null,
    run_state: "running",
    run_state_detail: null,
    margin_keys: 0,
    margin_measured: 0,
    margin_stale: 0,
    margin_failed: 0,
    margin_unmeasured: 0,
    margin_oldest_ms: null,
    margin_last_failure: null,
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
    stock_options_out_of_live: 0,
    duplicate_pair_taken: 0,
    duplicate_refuted: 0,
    exits_held: 0,
    exits_refuted: 0,
    depth_thinned: 0,
    depth_pad_percent: 10,
    minimum_hold_ms: 2000,
    exits_waiting_hold: 0,
    exits_deferred_by_hold: 0,
    exits_awaiting_prequote: 0,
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

export function helper(overrides: Partial<HelperView> = {}): HelperView {
  return {
    configured: false,
    state: "not_configured",
    detail: "not configured",
    client_id: null,
    expires_at_ms: null,
    attempts_today: 0,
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

export function algorithmView(overrides: Partial<AlgorithmView> = {}): AlgorithmView {
  return {
    key: "box_arbitrage",
    label: "box arbitrage",
    on: true,
    mode: "paper",
    effective: "paper",
    state: "running · paper",
    holds: { paper: 0, live: 0 },
    pnl: { paper: "0.00", live: "0.00" },
    pages: ["controls", "telemetry"],
    on_refusal: null,
    mode_refusal: null,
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
    margin_gap: { p50: null, p90: null, samples: 0 },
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
    entries_refused_unsettled: 0,
    entries_refused_stock_option: 0,
    entries_refused_order_window: 0,
    requotes: 0,
    requotes_finishing: 0,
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
  feed: "Main feed",
  order_updates: "Order updates",
  selector: "Selector",
  margin_sense: "Margin Sense",
  watcher: "Watcher",
  pre_trade: "Quote + margin",
  executioner: "Executioner",
  broker: "Dhan orders",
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
  return { from, to, carries: `${from} to ${to}`, count, enabled: true };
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
    rows_written: 0,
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
    helper: helper(),
    calendar: { holidays: [], sessions: [], file_holidays: 0 },
    market: market(),
    metrics: metrics(),
    switches: switches(),
    algorithms: [algorithmView()],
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
    ready: true,
    ready_reasons: [],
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
