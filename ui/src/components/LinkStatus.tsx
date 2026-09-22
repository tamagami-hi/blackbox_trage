import { isStale, statusLabel, useEngine } from "../stores/engine";
import { formatMillis } from "./Value";

export function LinkStatus() {
  const store = useEngine();
  const stale = isStale(store, Date.now());
  const label = statusLabel(store.link, stale);
  const state =
    store.link === "unavailable"
      ? "down"
      : store.link === "open" && !stale
        ? "live"
        : "stale";

  return (
    <div className="link-status" data-state={state}>
      <span className="dot" aria-hidden="true" />
      <span role="status">{label}</span>
      {store.publishIntervalMs === null ? null : (
        <span>{formatMillis(store.publishIntervalMs)}</span>
      )}
      {store.gaps === 0 ? null : <span>{store.gaps} gap(s)</span>}
      {store.error === null ? null : <span className="error">{store.error}</span>}
    </div>
  );
}
