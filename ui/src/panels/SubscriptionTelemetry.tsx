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
            ["option chain", <span className="value waiting">—</span>],
            ["total", <span className="value waiting">—</span>],
            ["connections", <span className="value waiting">—</span>],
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
          ["option chain now", `${formatInteger(catalog.option_instruments)} whole chains`],
          [
            "ATM ±5 band",
            catalog.band_subscribed > 0
              ? `${formatInteger(catalog.band_subscribed)} legs selected · ${formatInteger(
                  catalog.band_ladders,
                )} ladders`
              : catalog.band_legs === 0
                ? "—"
                : `${formatInteger(catalog.band_legs)} legs planned · awaiting spot prices`,
          ],
          [
            "one-shot subscribe",
            catalog.planned_total > 0
              ? `${formatInteger(catalog.planned_total)} in ${formatInteger(
                  catalog.planned_messages,
                )} messages, ready`
              : "not built yet",
          ],
          [
            "total",
            `${formatInteger(catalog.total_instruments)} in ${formatInteger(
              catalog.total_messages,
            )} messages`,
          ],
          ["connections", formatInteger(catalog.connections_required)],
          [
            "underlyings",
            `${formatInteger(catalog.index_underlyings)} index, ${formatInteger(
              catalog.stock_underlyings,
            )} stock`,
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

      {catalog.dropped.length === 0 ? null : (
        <p className="reasons" style={{ listStyle: "none", paddingLeft: 0 }}>
          dropped for having no spot instrument: {catalog.dropped.join(", ")}
        </p>
      )}
    </Panel>
  );
});
