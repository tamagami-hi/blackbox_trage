import { isStale, statusLabel, useEngine } from "../stores/engine";

export function LinkStatus() {
  const store = useEngine();
  const stale = isStale(store, Date.now());
  const label = statusLabel(store.link, stale);
  const tone = store.link === "open" && !stale ? "live" : "warn";

  return (
    <div className="link" data-tone={tone}>
      <span className="dot" aria-hidden="true" />
      <span role="status">{label}</span>
      {store.publishIntervalMs === null ? null : (
        <span className="muted">{store.publishIntervalMs} ms</span>
      )}
      {store.gaps === 0 ? null : (
        <span className="muted">{store.gaps} gap(s)</span>
      )}
      {store.error === null ? null : <span className="error">{store.error}</span>}
    </div>
  );
}
