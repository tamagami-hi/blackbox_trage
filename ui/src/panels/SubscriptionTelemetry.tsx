import { memo } from "react";
import { Facts, Panel } from "../components/Panel";
import { Pill } from "../components/Pill";
import { formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";

const EXPECTED_SPOT = 215;

export function loadedTone(
  spot: number,
  selected: number,
  planned: number,
): { tone: "good" | "warn" | "off"; label: string } {
  if (spot >= EXPECTED_SPOT && planned > 0 && selected >= planned) {
    return { tone: "good", label: "full" };
  }
  if (spot > 0 || selected > 0) {
    return { tone: "warn", label: "partial" };
  }
  return { tone: "off", label: "not loaded" };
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
            ["spot / equity", <span className="value waiting">—</span>],
            ["ATM ±5 band", <span className="value waiting">—</span>],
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
  const market = feed?.market_data ?? {
    generation: 0,
    messages_sent: 0,
    spots_live: 0,
    contracts_live: 0,
    depth_live: 0,
    updated_last_second: 0,
    updates_this_tick: 0,
    packets: 0,
    unsupported: 0,
    unrouted: 0,
    malformed: 0,
    length_mismatch: 0,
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
          [
            "spot / equity",
            `${formatInteger(catalog.spot_instruments)} of ${formatInteger(EXPECTED_SPOT)}`,
          ],
          [
            "ATM ±5 band",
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
            "spots quoting",
            `${formatInteger(market.spots_live)} of ${formatInteger(catalog.spot_instruments)}`,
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
        ]}
      />

      {overCapacity ? (
        <p className="error">
          {`${formatInteger(catalog.planned_total)} instruments is over the ${formatInteger(
            catalog.per_connection,
          )} a single connection holds; a second socket is not built`}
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
