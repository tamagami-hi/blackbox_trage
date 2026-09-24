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
  closed_at_ms: number | null;
  expected_net: string;
  gross_edge: string;
  margin: string;
  margin_basis: string;
  rate_card_version: string;
  profile_revision: number | null;
  exit_reason: string | null;
  realised_net: string | null;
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
  body: string;
  readable: boolean;
}

export interface PostbackDay {
  total: number;
  unreadable: number;
  rows: PostbackRow[];
}

export interface TradeDay {
  day: string;
  days: string[];
  journal_records: number;
  torn_tail: string | null;
  damage: string | null;
  cycles: TradeCycle[];
  postbacks: PostbackDay;
}
