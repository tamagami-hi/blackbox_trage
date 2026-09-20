import { useEffect } from "react";
import { LinkStatus } from "./components/LinkStatus";
import { EngineMasterControl } from "./pages/EngineMasterControl";
import { closeStream, useEngine } from "./stores/engine";

export function App() {
  const connect = useEngine((store) => store.connect);

  useEffect(() => {
    connect();
    return closeStream;
  }, [connect]);

  return (
    <div className="shell">
      <header className="topbar">
        <span className="wordmark">Blackbox · Arbitrage Engine</span>
        <nav className="nav">
          <span>Engine master control</span>
        </nav>
        <span className="mode">
          mode <strong>master</strong>
        </span>
        <LinkStatus />
      </header>
      <main style={{ display: "contents" }}>
        <EngineMasterControl />
      </main>
    </div>
  );
}
