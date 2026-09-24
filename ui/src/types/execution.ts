export interface HeldBoxView {
  intent: string;
  state: string;
  margin_held: string;
  filled_units: number[];
  requested_units: number;
}

export interface ResidualBoxView {
  intent: string;
  residual_units: number[];
  requested: boolean;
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
  realised_gains: string;
  realised_losses: string;
  entries_accepted: number;
  entries_established: number;
  entries_aborted: number;
  entries_refused_duplicate: number;
  exits_accepted: number;
  exits_settled: number;
  exits_refused_unknown: number;
  unwinds_requested: number;
  unwinds_accepted: number;
  unwinds_flattened: number;
  unwinds_refused_unknown: number;
  commands_refused_stopped: number;
  entries_refused_draining: number;
  commands_refused_live_off: number;
  failures: number;
  open_boxes: number;
  unresolved_boxes: number;
  awaiting_unwind: number;
  open: HeldBoxView[];
  unresolved: HeldBoxView[];
  residual: ResidualBoxView[];
}
