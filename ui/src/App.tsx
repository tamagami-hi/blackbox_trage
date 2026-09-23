import { useEffect, useState } from "react";
import { LinkStatus } from "./components/LinkStatus";
import { EngineMasterControl } from "./pages/EngineMasterControl";
import { TradeControls } from "./pages/TradeControls";
import { closeStream, useEngine } from "./stores/engine";

/**
 * Two pages, chosen here rather than by a router.
 *
 * The console is one origin behind one Access application and has exactly two
 * destinations; a routing library would add a dependency and a URL surface for
 * a choice between two words. When a third page earns its place this becomes a
 * router, and not before.
 */
const PAGES = [
  { key: "master", label: "Engine master control" },
  { key: "trade", label: "Trade controls" },
] as const;

type PageKey = (typeof PAGES)[number]["key"];

export function App() {
  const connect = useEngine((store) => store.connect);
  const [page, setPage] = useState<PageKey>("master");

  useEffect(() => {
    connect();
    return closeStream;
  }, [connect]);

  return (
    <div className="shell">
      <header className="topbar">
        <span className="wordmark">Blackbox · Arbitrage Engine</span>
        <nav className="nav">
          {PAGES.map((entry) => (
            <button
              key={entry.key}
              type="button"
              data-on={page === entry.key}
              aria-current={page === entry.key ? "page" : undefined}
              onClick={() => setPage(entry.key)}
            >
              {entry.label}
            </button>
          ))}
        </nav>
        <span className="mode">
          mode <strong>{page}</strong>
        </span>
        <LinkStatus />
      </header>
      <main style={{ display: "contents" }}>
        {page === "master" ? <EngineMasterControl /> : <TradeControls />}
      </main>
    </div>
  );
}
