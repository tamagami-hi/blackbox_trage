export interface CollectorView {
  runs: number;
  day: string | null;
  database_configured: boolean;
  journal_records: number;
  projected_records: number;
  rows_written: number;
  projection_error: string | null;
  notified_seq: number;
  notices_sent: number;
  notice_error: string | null;
}
