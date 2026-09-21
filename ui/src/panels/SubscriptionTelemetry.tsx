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
            "whole chains parsed",
            `${formatInteger(catalog.option_instruments)} legs, not subscribed`,
          ],
        ]}
      />

      <table className="measurements" style={{ marginTop: "0.625rem" }}>
        <thead>
          <tr>
            <th>chain</th>
            <th>expiry</th>
            <th>contracts</th>
          </tr>
        </thead>
        <tbody>
          {catalog.chains.map((chain) => (
            <tr key={`${chain.segment}-${chain.symbol}`}>
              <td>{chain.symbol}</td>
              <td>{chain.expiry}</td>
              <td>{formatInteger(chain.contracts)}</td>
            </tr>
          ))}
        </tbody>
      </table>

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
