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
  entries_refused_duplicate: number;
  entries_refused_exact_margin: number;
  entries_refused_quote: number;
  exits_refused_quote: number;
  exits_accepted: number;
  exits_settled: number;
  exits_refused_unknown: number;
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
  retries: number;
  retries_stale: number;
  open: HeldBoxView[];
  unresolved: HeldBoxView[];
  residual: ResidualBoxView[];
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

export interface CollectorView {
  runs: number;
  day: string | null;
  database_configured: boolean;
  journal_records: number;
  projected_records: number;
  projections: number;
  rows_written: number;
  projected_at_ms: number | null;
  projection_error: string | null;
  notified_seq: number;
  notices_sent: number;
  notice_error: string | null;
}
