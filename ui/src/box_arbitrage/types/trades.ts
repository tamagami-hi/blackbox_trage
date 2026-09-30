export interface TradeStep {
  seq: number;
  at_ms: number;
  kind: string;
  detail: string;
}

export interface TradeOrder {
  phase: string;
  role: string;
  side: string;
  security_id: number;
  limit: string;
  quantity_units: number;
  correlation: string | null;
  broker_ref: string | null;
  dispatched_at_ms: number | null;
  acknowledged_at_ms: number | null;
  filled_units: number;
  average_price: string | null;
  fills: number;
  status: string;
  rejection: string | null;
}

export interface TradeCycle {
  intent: string;
  box_key: string;
  mode: string;
  symbol: string;
  expiry: string;
  direction: string;
  lower_strike: string;
  upper_strike: string;
  quantity_units: number;
  state: string;
  opened_at_ms: number;
  established_at_ms: number | null;
  closed_at_ms: number | null;
  expected_net: string;
  gross_edge: string;
  margin: string;
  margin_basis: string;
  rate_card_version: string;
  profile_revision: number | null;
  exit_reason: string | null;
  realised_net: string | null;
  entry_charges: string | null;
  exit_charges: string | null;
  detail: string | null;
  orders: TradeOrder[];
  steps: TradeStep[];
}

export interface PostbackRow {
  received_at_ms: number | null;
  source: string | null;
  bytes: number;
  order_id: string | null;
  correlation_id: string | null;
  status: string | null;
  box_intent: string | null;
  leg: string | null;
  contract: string | null;
  side: string | null;
  quantity: string | null;
  filled: string | null;
  price: string | null;
  average: string | null;
  error: string | null;
  body: string;
  readable: boolean;
}

export interface PostbackDay {
  total: number;
  unreadable: number;
  rows: PostbackRow[];
}

export interface Realised {
  gains: string;
  losses: string;
  net: string;
}

export interface ByMode<T> {
  paper: T;
  live: T;
}

export interface ModeDay {
  settled: number;
  aborted: number;
  unwound: number;
  realised: Realised;
}

export interface DayLedger extends ByMode<ModeDay> {
  day: string;
}

export interface ModeTotals {
  boxes: number;
  established: number;
  settled: number;
  aborted: number;
  unwound: number;
  realised: Realised | null;
}

export interface AllTime extends ByMode<ModeTotals> {
  days: number;
  first_day: string | null;
  by_day: DayLedger[];
  unreadable: string[];
}

export interface TradeDay {
  day: string;
  days: string[];
  journal_records: number;
  torn_tail: string | null;
  damage: string | null;
  cycles: TradeCycle[];
  realised: ByMode<Realised>;
  all_time: AllTime;
  postbacks: PostbackDay;
}

export interface MissedRow {
  box_id: string;
  first_seen_ms: number;
  touch_net: string;
  depth_net: string | null;
}

export interface MissedView {
  distinct: number;
  recent: MissedRow[];
}

export interface OpportunityRow {
  symbol: string;
  expiry: string;
  best_box: string;
  direction: string;
  quantity: number;
  expected_net: string;
  gross_edge: string;
  margin_required: string;
  qualified: number;
  qualifying_since_ms: number;
  share_of_gate_percent: number | null;
  status: string;
}

export interface OpportunitiesView {
  qualifying: number;
  near: number;
  pass_at_ms: number;
  empty_reason: string | null;
  rows: OpportunityRow[];
}
