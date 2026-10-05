import type { GapView } from "../../types/feed";
export interface HeldBoxView {
  intent: string;
  state: string;
  margin_held: string;
  margin_cached: string | null;
  margin_exact: string | null;
  filled_units: number[];
  requested_units: number;
}

export interface ResidualBoxView {
  intent: string;
  residual_units: number[];
  requested: boolean;
}

export interface ModeView {
  sent: number;
  established: number;
  settled: number;
  aborted: number;
  unwound: number;
  open: number;
  realised_gains: string | null;
  realised_losses: string | null;
  realised_net: string | null;
}

export interface ExecutionView {
  recovered: boolean;
  recovery_failed: string | null;
  mode: string;
  day: string | null;
  journal_records: number;
  torn_tail: string | null;
  discarded_bytes: number;
  committed_margin: string | null;
  paper: ModeView;
  live: ModeView;
  entries_accepted: number;
  entries_established: number;
  entries_aborted: number;
  entries_missed: number;
  fastest_round_trip_ms: number | null;
  margin_gap: GapView;
  entries_refused_duplicate: number;
  entries_refused_unsettled: number;
  entries_refused_stock_option: number;
  entries_refused_order_window: number;
  entries_refused_exact_margin: number;
  entries_refused_quote: number;
  entries_unquoted: number;
  entries_margin_unmeasured: number;
  exits_refused_quote: number;
  exits_unquoted: number;
  exits_accepted: number;
  exits_settled: number;
  exits_refused_unknown: number;
  exits_requested: number;
  exits_refused_request: number;
  unwinds_requested: number;
  unwinds_accepted: number;
  unwinds_flattened: number;
  unwinds_refused_unknown: number;
  commands_refused_stopped: number;
  entries_refused_draining: number;
  commands_refused_order_day: number;
  orders_today: number;
  orders_busiest_second: number;
  failures: number;
  open_boxes: number;
  unresolved_boxes: number;
  awaiting_unwind: number;
  broker_updates: number;
  broker_updates_unmatched: number;
  broker_conflicts: number;
  status_reads: number;
  rewinds: number;
  rewinds_fail_safe: number;
  retries: number;
  retries_stale: number;
  retries_wound_down: number;
  retries_paused: number;
  requotes: number;
  requotes_finishing: number;
  open: HeldBoxView[];
  unresolved: HeldBoxView[];
  residual: ResidualBoxView[];
  exit_requested: string[];
  funds: FundsView;
}

export interface FundsView {
  source: string;
  available: string | null;
  utilised: string | null;
  sod_limit: string | null;
  collateral: string | null;
  receivable: string | null;
  blocked_payout: string | null;
  withdrawable: string | null;
  held_at_reconciliation: string | null;
  authoritative: string | null;
  reconciled_at_ms: number | null;
  failure: string | null;
  reads: number;
}

