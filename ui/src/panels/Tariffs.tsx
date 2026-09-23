import { memo, useMemo, useState } from "react";
import { api } from "../api/client";
import { Hint } from "../components/Hint";
import { Panel } from "../components/Panel";
import { useEngine } from "../stores/engine";
import type { TariffRowView, TariffsView, Tariffs as TariffValues } from "../types/api";

/**
 * Statutory charges are the one set of numbers in this engine that move for
 * reasons outside it: a Finance Act, an NSE circular, a GST revision. They are
 * held in the profile so a rate change is an edit rather than a deploy, and
 * this panel is where that edit happens.
 *
 * Rates are stored as micro-percent — percent x 1,000,000 — because the source
 * documents print percentages and an operator copying one should type what the
 * page says. The field below takes `0.15` and stores `150000`.
 */
const MICRO_PER_PERCENT = 1_000_000;
const MAX_PERCENT = 100;

type Draft = Record<string, string>;

function toMicroPercent(typed: string): number | null {
  const trimmed = typed.trim();
  if (trimmed === "") {
    return null;
  }
  const percent = Number(trimmed);
  if (!Number.isFinite(percent) || percent < 0 || percent > MAX_PERCENT) {
    return null;
  }
  // Round rather than truncate: 0.03503 typed as a float is 0.035029999...,
  // and truncating would quietly shave the last digit off a published rate.
  return Math.round(percent * MICRO_PER_PERCENT);
}

function draftOf(tariffs: TariffsView): Draft {
  const draft: Draft = {
    brokerage_per_order_paise: (tariffs.brokerage_per_order_paise / 100).toFixed(2),
  };
  for (const row of tariffs.rows) {
    draft[row.key] = row.percent;
  }
  return draft;
}

function RateRow({
  row,
  draft,
  editing,
  onChange,
}: {
  row: TariffRowView;
  draft: string;
  editing: boolean;
  onChange: (key: string, value: string) => void;
}) {
  const invalid = editing && toMicroPercent(draft) === null;
  return (
    <tr data-invalid={invalid}>
      <td>
        {row.label}
        <Hint label={row.label} text={`${row.basis}. Source: ${row.source}.`} />
      </td>
      <td className="n">
        {editing ? (
          <input
            className="rate"
            type="text"
            inputMode="decimal"
            value={draft}
            aria-label={`${row.label} percent`}
            aria-invalid={invalid}
            onChange={(event) => onChange(row.key, event.target.value)}
          />
        ) : (
          `${row.percent}%`
        )}
      </td>
      <td className="muted">{row.basis}</td>
    </tr>
  );
}

export const Tariffs = memo(function Tariffs() {
  const tariffs = useEngine((store) => store.snapshot?.profiles_view?.tariffs ?? null);
  const activeName = useEngine((store) => store.snapshot?.profiles_view?.active_name ?? null);
  const activeRevision = useEngine(
    (store) => store.snapshot?.profiles_view?.active_revision ?? null,
  );

  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState<Draft>({});
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [saved, setSaved] = useState<number | null>(null);

  const complete = useMemo(() => {
    if (!editing || tariffs === null) {
      return false;
    }
    const brokerage = Number(draft.brokerage_per_order_paise);
    if (!Number.isFinite(brokerage) || brokerage < 0) {
      return false;
    }
    return tariffs.rows.every((row) => toMicroPercent(draft[row.key] ?? "") !== null);
  }, [draft, editing, tariffs]);

  if (tariffs === null) {
    return (
      <Panel title="Statutory charges" span={3} tone="control">
        <p className="muted">
          no profile revision is active, so no rate card is in force
        </p>
      </Panel>
    );
  }

  const begin = () => {
    setDraft(draftOf(tariffs));
    setProblem(null);
    setSaved(null);
    setEditing(true);
  };

  const change = (key: string, value: string) => {
    setDraft((held) => ({ ...held, [key]: value }));
  };

  const save = async () => {
    if (activeName === null) {
      setProblem("there is no active profile to save into");
      return;
    }
    setBusy(true);
    setProblem(null);
    try {
      // Read the saved profile back rather than reconstructing it: the console
      // knows about the tariffs and nothing else, and every other group must
      // survive untouched.
      const { profile } = await api.profile(activeName);
      const edited: TariffValues = {
        brokerage_per_order_paise: Math.round(
          Number(draft.brokerage_per_order_paise) * 100,
        ),
        sell_securities_transaction_tax: 0,
        exchange_transaction: 0,
        investor_protection_fund: 0,
        securities_board: 0,
        buy_stamp_duty: 0,
        goods_and_services_tax: 0,
      };
      for (const row of tariffs.rows) {
        const micro = toMicroPercent(draft[row.key] ?? "");
        if (micro === null) {
          setProblem(`${row.label} is not a percentage this engine can use`);
          setBusy(false);
          return;
        }
        (edited as unknown as Record<string, number>)[row.key] = micro;
      }
      const { revision } = await api.saveProfile(activeName, {
        ...profile,
        tariffs: edited,
      });
      setSaved(revision);
      setEditing(false);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(false);
    }
  };

  const apply = async () => {
    if (activeName === null || saved === null) {
      return;
    }
    setBusy(true);
    setProblem(null);
    try {
      await api.applyProfile(activeName, saved, activeRevision);
      setSaved(null);
    } catch (cause) {
      setProblem(String(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel
      title="Statutory charges"
      span={3}
      tone="control"
      aside={<span className="pill">{tariffs.version}</span>}
    >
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
              {editing ? (
                <input
                  className="rate"
                  type="text"
                  inputMode="decimal"
                  value={draft.brokerage_per_order_paise ?? ""}
                  aria-label="brokerage per order in rupees"
                  onChange={(event) =>
                    change("brokerage_per_order_paise", event.target.value)
                  }
                />
              ) : (
                `₹${tariffs.brokerage_per_order}`
              )}
            </td>
            <td className="muted">each order</td>
          </tr>
          {tariffs.rows.map((row) => (
            <RateRow
              key={row.key}
              row={row}
              draft={draft[row.key] ?? ""}
              editing={editing}
              onChange={change}
            />
          ))}
        </tbody>
      </table>

      <p className="muted" style={{ marginTop: "0.625rem" }}>
        {tariffs.contract_note_verified
          ? "reconciled against a real contract note"
          : "published rates, not yet reconciled against a contract note — a real fill may carry a head not modelled here"}
      </p>

      <div className="actions" style={{ marginTop: "0.625rem" }}>
        {editing ? (
          <>
            <button type="button" disabled={busy || !complete} onClick={save}>
              save a revision
            </button>
            <button type="button" disabled={busy} onClick={() => setEditing(false)}>
              discard
            </button>
          </>
        ) : (
          <button type="button" disabled={busy} onClick={begin}>
            edit rates
          </button>
        )}
        {saved === null ? null : (
          <button type="button" disabled={busy} onClick={apply}>
            apply revision {saved}
          </button>
        )}
      </div>

      {saved === null ? null : (
        <p className="muted">
          revision {saved} is saved and not yet in force; applying it takes effect at
          the next evaluation boundary
        </p>
      )}
      {problem === null ? null : <p className="error">{problem}</p>}
    </Panel>
  );
});
