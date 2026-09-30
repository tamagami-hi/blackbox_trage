export interface ProposalView {
  box_id: string;
  direction: string;
  quantity: number;
  gross_edge: string;
  expected_net: string;
  entry_charges: string;
  exit_charge_estimate: string;
  levels_used: number[];
  contract_ids: number[];
  margin_required: string;
  rate_card_version: string;
}

export interface ExitSignalView {
  intent: string;
  reason: string;
  net_pnl: string;
  realisable_net: string;
  remaining_edge: string;
}

export interface BoxMarkView {
  intent: string;
  mode: string;
  opened_at_ms: number;
  held_ms: number;
  book_age_ms: number | null;
  book: string;
  net_pnl: string | null;
  realisable_net: string | null;
  remaining_edge: string | null;
  closing_credit: string | null;
  exit_charge_estimate: string | null;
  profit_target: string | null;
  gap_to_target: string | null;
  convergence_threshold: string | null;
  minimum_exit_net: string | null;
  unpriced_reason: string | null;
}

export interface UnrealisedView {
  paper: string | null;
  live: string | null;
}

export interface MarksView {
  priced: number;
  unpriced: number;
  unrealised: UnrealisedView;
  rows: BoxMarkView[];
}

export interface WatcherView {
  configured: boolean;
  unconfigured_reason: string | null;
  authorising_arm: string;
  heartbeat_ms: number;
  evaluations: number;
  coalesced: number;
  heartbeats: number;
  last_sequence: number;
  last_scan_us: number;
  newest_update_age_us: number | null;
  proposals: number;
  touch_evaluated: number;
  touch_qualified: number;
  touch_unpriced: number;
  touch_best_net: string | null;
  depth_evaluated: number;
  depth_qualified: number;
  depth_unpriced: number;
  depth_best_net: string | null;
  open_boxes: number;
  exit_signals: number;
  generation: number;
  admitted: number;
  margin_unknown: number;
  margin_pending: number;
  insufficient_headroom: number;
  exact_above_headroom: number;
  entries_stopped: boolean;
  entries_stopped_reason: string | null;
  skipped_stopped: number;
  entries_drained: number;
  run_state: "running" | "draining" | "stopped";
  run_state_detail: string | null;
  margin_keys: number;
  margin_measured: number;
  margin_stale: number;
  margin_failed: number;
  margin_unmeasured: number;
  margin_oldest_ms: number | null;
  margin_last_failure: string | null;
  committed_reservations: number;
  base_budget: string;
  effective_budget: string;
  authoritative_budget: string | null;
  committed_margin: string | null;
  reserved_this_pass: string;
  in_flight_entries: number;
  in_flight_exits: number;
  in_flight_unwinds: number;
  in_flight_margin: string | null;
  duplicate_in_flight: number;
  duplicate_underlying_held: number;
  duplicate_pair_taken: number;
  duplicate_refuted: number;
  exits_held: number;
  exits_refuted: number;
  depth_thinned: number;
  deep_passed: number;
  deep_awaiting: number;
  deep_short: number;
  depth_pad_percent: number;
  minimum_hold_ms: number;
  exits_waiting_hold: number;
  exits_deferred_by_hold: number;
  commands_dropped: number;
  past_close_by: boolean;
  past_entries_stop: boolean;
  held_overnight: number;
  expiring_open: number;
  entries_after_entry_stop: number;
  revision: number | null;
  budget_since_ms: number | null;
  budget_realised_gains: string | null;
  budget_realised_losses: string | null;
  proposals_detail: ProposalView[];
  exits_detail: ExitSignalView[];
  marks: MarksView;
}

export interface EvaluationView {
  captures: number;
  deferred_captures: number;
  full_copies: number;
  buffer_allocations: number;
  buffer_reclamations: number;
  idle_buffers: number;
  sequence: number;
  copied_contracts: number;
  tracked_contracts: number;
  capture_us: number;
  newest_update_age_us: number | null;
  frame_interval_p50_us: number | null;
  band: string;
  selector_rebuilds: number;
  recentres: number;
  eligible_underlyings: number;
  incomplete_windows: number;
  unpriced_underlyings: number;
  pairs: number;
  eligible_strikes: number;
  excluded_strikes: number;
}
