import { useEffect, useState } from "react";
import { LinkStatus } from "./components/LinkStatus";
import { EngineMasterControl } from "./pages/EngineMasterControl";
import { TradeControls } from "./box_arbitrage/pages/TradeControls";
import { TradeTelemetry } from "./box_arbitrage/pages/TradeTelemetry";
import { closeStream, useEngine, useSpectator } from "./stores/engine";

const PAGES = [
  { key: "master", label: "Engine master control" },
  { key: "trade", label: "Trade controls" },
  { key: "telemetry", label: "Trade telemetry" },
] as const;

type PageKey = (typeof PAGES)[number]["key"];

export function App() {
  const connect = useEngine((store) => store.connect);
  const [page, setPage] = useState<PageKey>("master");
  const spectator = useSpectator();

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
      {spectator ? (
        <p className="spectator-banner" role="status">
          website: spectator. The engine runs and trades as normal; nothing here can change it.
          Send /master with the authenticator code from Telegram to take the website back.
        </p>
      ) : null}
      <main style={{ display: "contents" }}>
        {page === "master" ? (
          <EngineMasterControl />
        ) : page === "trade" ? (
          <TradeControls />
        ) : (
          <TradeTelemetry />
        )}
      </main>
    </div>
  );
}
