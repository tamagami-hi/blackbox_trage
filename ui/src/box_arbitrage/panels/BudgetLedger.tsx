import { memo } from "react";
import { Facts } from "../../components/Panel";
import { useEngine } from "../../stores/engine";
import type { MarginSettings, WatcherView } from "../../types/api";

type Row = [string, string];

const RUPEES = /^(-?)(\d+)\.(\d{2})$/;

export function paiseOf(text: string | null): bigint | null {
  if (text === null) {
    return null;
  }
  const match = RUPEES.exec(text.trim());
  if (match === null) {
    return null;
  }
  const [, sign = "", rupees = "0", paise = "00"] = match;
  const magnitude = BigInt(rupees) * 100n + BigInt(paise);
  return sign === "-" ? -magnitude : magnitude;
}

export function rupeesFrom(paise: bigint): string {
  const negative = paise < 0n;
  const magnitude = negative ? -paise : paise;
  const whole = magnitude / 100n;
  const cents = (magnitude % 100n).toString().padStart(2, "0");
  return `${negative ? "-" : ""}${whole}.${cents}`;
}

function counted(value: string | null, followed: boolean | undefined): string {
  if (value === null) {
    return "unknown: earlier journal days could not be read";
  }
  return `${value} · ${followed ? "counted" : "not counted"}`;
}

function headroomOf(authoritative: string | null, committed: string | null): string {
  const binding = paiseOf(authoritative);
  if (binding === null) {
    return "none: without an authoritative figure nothing is admitted";
  }
  const held = paiseOf(committed ?? "0.00");
  if (held === null) {
    return "unknown: the committed margin did not read";
  }
  return rupeesFrom(binding - held);
}

export function budgetRows(watcher: WatcherView, margin: MarginSettings | undefined): Row[] {
  return [
    ["base budget", watcher.base_budget],
    ["+ realised profit", counted(watcher.budget_realised_gains, margin?.increase_with_realised_profit)],
    ["− realised loss", counted(watcher.budget_realised_losses, margin?.decrease_with_realised_loss)],
    ["= effective budget", watcher.effective_budget],
    ["authoritative margin", watcher.authoritative_budget ?? "none"],
    ["committed", watcher.committed_margin ?? "nothing held"],
    ["headroom", headroomOf(watcher.authoritative_budget, watcher.committed_margin)],
  ];
}

export const BudgetLedger = memo(function BudgetLedger() {
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);
  const margin = useEngine((store) => store.snapshot?.profiles_view.active_profile?.margin);

  if (watcher === null || !watcher.configured) {
    return <p className="muted">no budget yet: the watcher is not running</p>;
  }
  return <Facts tight rows={budgetRows(watcher, margin)} />;
});
