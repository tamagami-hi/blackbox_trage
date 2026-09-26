import { Facts, Group } from "../../components/Panel";
import type { FundsView } from "../../types/api";

const shown = (value: string | null): string => value ?? "unknown";

const when = (at_ms: number | null): string =>
  at_ms === null ? "never" : new Date(at_ms).toLocaleTimeString("en-IN", { hour12: false });

export function FundsGroup({ funds }: { funds: FundsView }) {
  if (funds.reads === 0) {
    return null;
  }
  return (
    <Group label="Funds">
      <p className="muted">{funds.source}</p>
      <Facts
        tight
        rows={[
          ["broker available", shown(funds.available)],
          ["broker utilised", shown(funds.utilised)],
          ["start-of-day limit", shown(funds.sod_limit)],
          ["collateral", shown(funds.collateral)],
          ["receivable", shown(funds.receivable)],
          ["blocked payout", shown(funds.blocked_payout)],
          ["withdrawable", shown(funds.withdrawable)],
          ["held when reconciled", shown(funds.held_at_reconciliation)],
          ["authoritative for admission", funds.authoritative ?? "not rebased"],
          ["last reconciliation", when(funds.reconciled_at_ms)],
        ]}
      />
      {funds.failure === null ? null : (
        <p className="error">the last fund read failed: {funds.failure}</p>
      )}
    </Group>
  );
}
