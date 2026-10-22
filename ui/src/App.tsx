import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { LinkStatus } from "./components/LinkStatus";
import { EngineMasterControl } from "./pages/EngineMasterControl";
import { TradeControls } from "./box_arbitrage/pages/TradeControls";
import { TradeTelemetry } from "./box_arbitrage/pages/TradeTelemetry";
import { closeStream, useEngine, useSpectator } from "./stores/engine";
import type { AlgorithmEffective, AlgorithmPage, AlgorithmView } from "./types/api";

const PAGE_LABELS: Record<AlgorithmPage, string> = {
  controls: "Trade controls",
  telemetry: "Trade telemetry",
};

const BUILT: Record<string, Record<AlgorithmPage, () => ReactNode>> = {
  box_arbitrage: {
    controls: () => <TradeControls />,
    telemetry: () => <TradeTelemetry />,
  },
};

export interface Tab {
  key: string;
  label: string;
  pages: AlgorithmPage[];
  effective: AlgorithmEffective | null;
}

const BEFORE_ALGORITHMS: Tab[] = [
  {
    key: "box_arbitrage",
    label: "box arbitrage",
    pages: ["controls", "telemetry"],
    effective: null,
  },
];

export function tabsOf(algorithms: AlgorithmView[] | undefined): Tab[] {
  if (algorithms === undefined) {
    return BEFORE_ALGORITHMS;
  }
  return algorithms
    .filter((algorithm) => algorithm.on && algorithm.pages.length > 0)
    .map((algorithm) => ({
      key: algorithm.key,
      label: algorithm.label,
      pages: algorithm.pages,
      effective: algorithm.effective,
    }));
}

type Chosen = { key: string; page: AlgorithmPage } | null;

export function App() {
  const connect = useEngine((store) => store.connect);
  const algorithms = useEngine((store) => store.snapshot?.algorithms);
  const [chosen, setChosen] = useState<Chosen>(null);
  const spectator = useSpectator();

  useEffect(() => {
    connect();
    return closeStream;
  }, [connect]);

  const tabs = tabsOf(algorithms);
  const tab = chosen === null ? undefined : tabs.find((entry) => entry.key === chosen.key);
  const page =
    tab !== undefined && chosen !== null && tab.pages.includes(chosen.page)
      ? chosen.page
      : tab?.pages[0];
  const shown = tab !== undefined && page !== undefined ? BUILT[tab.key]?.[page] : undefined;
  const open = (entry: Tab) =>
    setChosen({
      key: entry.key,
      page: chosen?.key === entry.key ? chosen.page : (entry.pages[0] ?? "controls"),
    });

  return (
    <div className="shell">
      <header className="topbar">
        <span className="wordmark">Blackbox · Arbitrage Engine</span>
        <nav className="nav">
          <button
            type="button"
            data-on={tab === undefined}
            aria-current={tab === undefined ? "page" : undefined}
            onClick={() => setChosen(null)}
          >
            Engine master control
          </button>
          {tabs.map((entry) => (
            <span key={entry.key} className="nav-algorithm">
              <button
                type="button"
                data-on={tab?.key === entry.key}
                aria-current={tab?.key === entry.key && page === undefined ? "page" : undefined}
                onClick={() => open(entry)}
              >
                {entry.label}
              </button>
              {tab?.key === entry.key
                ? entry.pages.map((candidate) => (
                    <button
                      key={candidate}
                      type="button"
                      className="nav-page"
                      data-on={page === candidate}
                      aria-current={page === candidate ? "page" : undefined}
                      onClick={() => setChosen({ key: entry.key, page: candidate })}
                    >
                      {PAGE_LABELS[candidate]}
                    </button>
                  ))
                : null}
            </span>
          ))}
        </nav>
        <span className="mode">
          mode{" "}
          <strong>
            {tab === undefined || page === undefined ? "master" : `${tab.label} · ${page}`}
          </strong>
          {tab?.effective == null ? null : (
            <span className="mode-effective" data-effective={tab.effective}>
              {" · "}
              {tab.effective}
            </span>
          )}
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
        {tab === undefined ? (
          <EngineMasterControl />
        ) : shown === undefined ? (
          <p className="muted">no pages are built for {tab.label} yet</p>
        ) : (
          shown()
        )}
      </main>
    </div>
  );
}
