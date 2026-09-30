import { memo, type ReactNode } from "react";
import { Facts, Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";

export function loadedTone(
  spot: number,
  selected: number,
  planned: number,
): { tone: "good" | "warn" | "off"; label: string } {
  if (spot > 0 && planned > 0 && selected >= planned) {
    return { tone: "good", label: "full" };
  }
  if (spot > 0 || selected > 0) {
    return { tone: "warn", label: "partial" };
  }
  return { tone: "off", label: "not loaded" };
}

function faults(unordered: number, negative: number): [string, ReactNode][] {
  const rows: [string, ReactNode][] = [];
  if (unordered > 0) {
    rows.push([
      "books out of price order, dropped",
      <span className="error">{formatInteger(unordered)}</span>,
    ]);
  }
  if (negative > 0) {
    rows.push([
      "negative quantities read as none",
      <span className="error">{formatInteger(negative)}</span>,
    ]);
  }
  return rows;
}

export const SubscriptionTelemetry = memo(function SubscriptionTelemetry() {
  const catalog = useEngine((store) => store.snapshot?.catalog ?? null);
  const feed = useEngine((store) => store.snapshot?.feed ?? null);

  if (catalog === null) {
    return (
      <Panel
        title="Subscription universe"
        span={3}
        aside={<Pill tone="off">not loaded</Pill>}
      >
        <Facts
          rows={[
            ["spots by REST", <span className="value waiting">—</span>],
            ["ATM band", <span className="value waiting">—</span>],
            ["to subscribe", <span className="value waiting">—</span>],
            ["connections", <span className="value waiting">—</span>],
            ["headroom", <span className="value waiting">—</span>],
            ["underlyings", <span className="value waiting">—</span>],
          ]}
        />
        <p className="engine-note" style={{ margin: "var(--space-3) 0 0" }}>
          no instrument universe loaded yet
        </p>
      </Panel>
    );
  }

  const loaded = loadedTone(
    catalog.spot_instruments,
    catalog.band_subscribed,
    catalog.band_legs,
  );
  const ready = catalog.planned_total > 0;
  const overCapacity = ready && catalog.planned_total > catalog.per_connection;
  const spots = feed?.market_data.spot_quotes ?? null;
  const market = feed?.market_data ?? {
    generation: 0,
    messages_sent: 0,
    contracts_live: 0,
    depth_live: 0,
    updated_last_second: 0,
    updates_this_tick: 0,
    packets: 0,
    unsupported: 0,
    unrouted: 0,
    malformed: 0,
    length_mismatch: 0,
    depth_unordered: 0,
    negative_quantity: 0,
  };
  const subscribed = feed?.subscribed ?? 0;
  const refused = market.unrouted + market.malformed + market.unsupported;

  return (
    <Panel
      title="Subscription universe"
      span={3}
      aside={<Pill tone={loaded.tone}>{loaded.label}</Pill>}
    >
      <Facts
        rows={[
          ["spots by REST", formatInteger(catalog.spot_instruments)],
          [
            `ATM ±${formatInteger(catalog.strikes_per_side)} band`,
            catalog.band_subscribed > 0
              ? `${formatInteger(catalog.band_subscribed)} legs · ${formatInteger(
                  catalog.band_ladders,
                )} ladders`
              : catalog.band_legs === 0
                ? "—"
                : `${formatInteger(catalog.band_legs)} planned · awaiting spot prices`,
          ],
          [
            "to subscribe",
            ready
              ? `${formatInteger(catalog.planned_total)} in ${formatInteger(
                  catalog.planned_messages,
                )} messages`
              : "not built yet",
          ],
          [
            "connections",
            ready
              ? `${formatInteger(catalog.planned_connections)} of ${formatInteger(
                  catalog.max_connections,
                )}`
              : "—",
          ],
          [
            "headroom",
            ready
              ? overCapacity
                ? `over by ${formatInteger(catalog.planned_total - catalog.per_connection)}`
                : `${formatInteger(catalog.planned_spare)} of ${formatInteger(
                    catalog.per_connection,
                  )} spare`
              : "—",
          ],
          [
            "underlyings",
            `${formatInteger(catalog.index_underlyings)} index, ${formatInteger(
              catalog.stock_underlyings,
            )} stock`,
          ],
          [
            "requested",
            market.messages_sent === 0
              ? "nothing sent yet"
              : `${formatInteger(subscribed)} sent in ${formatInteger(
                  market.messages_sent,
                )} messages`,
          ],
          [
            "spots priced by REST",
            spots === null
              ? "—"
              : `${formatInteger(spots.tracked - spots.missing)} of ${formatInteger(spots.tracked)}`,
          ],
          [
            "legs quoting",
            `${formatInteger(market.contracts_live)} of ${formatInteger(catalog.band_subscribed)}`,
          ],
          [
            "legs with a book",
            `${formatInteger(market.depth_live)} of ${formatInteger(catalog.band_subscribed)}`,
          ],
          [
            "packets refused",
            <span className={refused > 0 ? "error" : undefined}>
              {`${formatInteger(market.unrouted)} unrouted, ${formatInteger(
                market.malformed,
              )} malformed, ${formatInteger(market.unsupported)} unsupported`}
            </span>,
          ],
          ["length mismatches", formatInteger(market.length_mismatch)],
          ...faults(market.depth_unordered, market.negative_quantity),
        ]}
      />

      {overCapacity ? (
        <p className="error">
          {`${formatInteger(catalog.planned_total)} instruments at ATM ±${formatInteger(
            catalog.strikes_per_side,
          )} is over the ${formatInteger(
            catalog.per_connection,
          )} one connection holds, so nothing is subscribed today`}
        </p>
      ) : null}

      {catalog.dropped.length === 0 ? null : (
        <p className="reasons" style={{ listStyle: "none", paddingLeft: 0 }}>
          dropped for having no spot instrument: {catalog.dropped.join(", ")}
        </p>
      )}
    </Panel>
  );
});
