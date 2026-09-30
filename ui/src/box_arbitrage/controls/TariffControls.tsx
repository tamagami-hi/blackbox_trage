import { memo } from "react";
import { Hint } from "../../components/Hint";
import { Group, Panel } from "../../components/Panel";
import { TypedInput, paiseOf, rupeesOf } from "../../components/Field";
import { useEngine } from "../../stores/engine";
import { useProfile } from "../stores/profile";
import type { ChargeCheck, Tariffs, TariffRowView } from "../../types/api";
import { formatClock } from "../../components/Value";
import { ScrollTable } from "../../components/ScrollTable";

const MICRO_PER_PERCENT = 1_000_000;
const MAX_PERCENT = 100;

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

export function checkSummary(check: ChargeCheck | null): string {
  if (check === null) {
    return "published rates, not yet reconciled: no live trade has been checked against Dhan's Trade History";
  }
  if (check.live_orders === 0) {
    return `published rates: no live order on ${check.day}, so there is nothing to check; paper has none`;
  }
  if (check.orders_compared === 0) {
    return `${check.orders_waiting} live orders wait for Dhan's Trade History; read again after the next box closes or after 15:30`;
  }
  const waiting =
    check.orders_waiting === 0 ? "" : `; ${check.orders_waiting} still wait for Dhan's Trade History`;
  return `${check.orders_compared} of ${check.live_orders} live orders on ${check.day} compared with Dhan's Trade History at ${formatClock(check.checked_at_ms)}${waiting}`;
}

function ChargeCheckLine() {
  const check = useEngine((store) => store.snapshot?.charges ?? null);
  return (
    <>
      <p className="muted">{checkSummary(check)}</p>
      {check?.failure === null || check === null ? null : (
        <p className="error">the last check failed: {check.failure}</p>
      )}
      {check === null || check.heads.length === 0 ? null : (
        <ScrollTable className="tariffs" rows={check.heads.length}>
          <thead>
            <tr>
              <th>charge</th>
              <th>engine</th>
              <th>Dhan</th>
              <th>difference</th>
              <th>Dhan implies</th>
            </tr>
          </thead>
          <tbody>
            {check.heads.map((head) => (
              <tr key={head.head}>
                <td>{head.head}</td>
                <td>{head.engine}</td>
                <td>{head.dhan}</td>
                <td className={head.matches ? undefined : "error"}>{head.difference}</td>
                <td>{head.matches ? "matches" : (head.implied ?? "—")}</td>
              </tr>
            ))}
          </tbody>
        </ScrollTable>
      )}
    </>
  );
}

export const TariffControls = memo(function TariffControls() {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);
  const active = useEngine(
    (store) =>
      store.snapshot?.profiles_view?.tariffs ?? store.snapshot?.profiles_view?.published_card ?? null,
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
        <ScrollTable className="tariffs" rows={RATE_KEYS.length}>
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
        </ScrollTable>
      </Group>

      <ChargeCheckLine />
    </Panel>
  );
});
