import { memo } from "react";
import { Hint } from "../../components/Hint";
import { Group, Panel } from "../../components/Panel";
import { TypedInput, paiseOf, rupeesOf } from "../../components/Field";
import { useEngine } from "../../stores/engine";
import { useProfile } from "../../stores/profile";
import type { Tariffs, TariffRowView } from "../../types/api";

/**
 * Statutory charges are the one set of numbers here that move for reasons
 * outside this engine: a Finance Act, an NSE circular, a GST revision. They sit
 * in the profile so a rate change is an edit and an Apply rather than a deploy.
 *
 * Rates are stored as micro-percent — percent x 1,000,000 — because every source
 * prints a percentage, and an operator transcribing a circular should type what
 * the page says. `0.15` in the field becomes `150000` on the wire.
 */
const MICRO_PER_PERCENT = 1_000_000;
const MAX_PERCENT = 100;

/** The order the rows are shown in, and the only keys this panel may write. */
const RATE_KEYS = [
  "sell_securities_transaction_tax",
  "exchange_transaction",
  "investor_protection_fund",
  "securities_board",
  "buy_stamp_duty",
  "goods_and_services_tax",
] as const;

type RateKey = (typeof RATE_KEYS)[number];

export function percentOf(microPercent: number): string {
  const text = (microPercent / MICRO_PER_PERCENT).toFixed(6);
  return text.replace(/\.?0+$/, "");
}

export function microPercentOf(typed: string): number | null {
  const trimmed = typed.trim();
  if (trimmed === "") {
    return null;
  }
  const percent = Number(trimmed);
  if (!Number.isFinite(percent) || percent < 0 || percent > MAX_PERCENT) {
    return null;
  }
  // Rounded rather than truncated: 0.03503 as a float is 0.035029999…, and
  // truncating would quietly shave the last digit off a published rate.
  return Math.round(percent * MICRO_PER_PERCENT);
}

function describe(
  key: RateKey,
  published: TariffRowView[],
): { label: string; basis: string; source: string } {
  const known = published.find((row) => row.key === key);
  if (known !== undefined) {
    return { label: known.label, basis: known.basis, source: known.source };
  }
  return { label: key.replace(/_/g, " "), basis: "", source: "" };
}

export const TariffControls = memo(function TariffControls() {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);
  // The active card's descriptions come from the engine, which owns what each
  // head is charged on. The editable numbers come from the draft. Mixing them
  // is deliberate: the labels are not the operator's to change.
  const active = useEngine(
    (store) => store.snapshot?.profiles_view?.tariffs ?? null,
  );

  if (draft === null) {
    return (
      <Panel title="Statutory charges" span={6} tone="control">
        <p className="muted">no profile is loaded</p>
      </Panel>
    );
  }

  const tariffs = draft.tariffs as Tariffs | undefined;
  if (tariffs === undefined) {
    return (
      <Panel title="Statutory charges" span={6} tone="control">
        <p className="error">this profile carries no tariffs group</p>
      </Panel>
    );
  }

  const published = active?.rows ?? [];
  const set = (change: Partial<Tariffs>) =>
    edit((held) => ({ ...held, tariffs: { ...tariffs, ...change } }));

  return (
    <Panel
      title="Statutory charges"
      span={6}
      tone="control"
      aside={active === null ? null : <span className="pill">{active.version}</span>}
    >
      <Group label="Rates">
        <table className="tariffs">
          <thead>
            <tr>
              <th>charge</th>
              <th className="n">rate</th>
              <th>charged on</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>
                brokerage
                <Hint
                  label="brokerage"
                  text="A flat amount per order, not a rate. Four legs in and four out is eight of these."
                />
              </td>
              <td className="n">
                <TypedInput
                  label="brokerage per order"
                  value={tariffs.brokerage_per_order_paise}
                  render={rupeesOf}
                  parse={paiseOf}
                  onCommit={(brokerage_per_order_paise) =>
                    set({ brokerage_per_order_paise })
                  }
                />
              </td>
              <td className="muted">each order, in rupees</td>
            </tr>
            {RATE_KEYS.map((key) => {
              const { label, basis, source } = describe(key, published);
              return (
                <tr key={key}>
                  <td>
                    {label}
                    {source === "" ? null : (
                      <Hint label={label} text={`${basis}. Source: ${source}.`} />
                    )}
                  </td>
                  <td className="n">
                    <TypedInput
                      label={`${label} percent`}
                      value={tariffs[key]}
                      render={percentOf}
                      parse={microPercentOf}
                      onCommit={(next) => set({ [key]: next } as Partial<Tariffs>)}
                    />
                  </td>
                  <td className="muted">{basis}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Group>

      <p className="muted">
        {active?.contract_note_verified === true
          ? "reconciled against a real contract note"
          : "published rates, not yet reconciled against a contract note — a real fill may carry a head not modelled here"}
      </p>
    </Panel>
  );
});
