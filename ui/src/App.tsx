import { useEffect } from "react";
import { LinkStatus } from "./components/LinkStatus";
import { LoginPanel } from "./components/LoginPanel";
import { Facts, Panel } from "./components/Panel";
import { Timeline } from "./components/Timeline";
import { closeStream, useEngine } from "./stores/engine";

const integer = new Intl.NumberFormat("en-IN");

function uptime(seconds: number): string {
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  if (days > 0) return `${days}d ${hours}h ${minutes}m`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m ${seconds % 60}s`;
}

export function App() {
  const connect = useEngine((store) => store.connect);
  const snapshot = useEngine((store) => store.snapshot);
  const readyReasons = useEngine((store) => store.readyReasons);

  useEffect(() => {
    connect();
    return closeStream;
  }, [connect]);

  const catalog = snapshot?.catalog ?? null;

  return (
    <main>
      <header>
        <h1>blackbox_trage</h1>
        <LinkStatus />
      </header>

      <Panel title="Engine">
        <Facts
          rows={[
            ["phase", snapshot?.phase_label ?? "—"],
            ["detail", snapshot?.detail === "" ? "—" : (snapshot?.detail ?? "—")],
            ["version", snapshot === null ? "—" : `${snapshot.version} (${snapshot.profile})`],
            ["uptime", snapshot === null ? "—" : uptime(snapshot.uptime_seconds)],
            ["trading day", snapshot?.as_of ?? "—"],
            ["sequence", snapshot === null ? "—" : integer.format(snapshot.sequence)],
          ]}
        />
        {readyReasons.length === 0 ? null : (
          <ul className="reasons">
            {readyReasons.map((reason) => (
              <li key={reason}>{reason}</li>
            ))}
          </ul>
        )}
      </Panel>

      <Panel title="Subscription universe">
        {catalog === null ? (
          <p className="muted">no instrument universe loaded yet</p>
        ) : (
          <>
            <Facts
              rows={[
                ["spot", `${integer.format(catalog.spot_instruments)} in ${catalog.spot_messages} messages`],
                ["index options", `${integer.format(catalog.option_instruments)} in ${catalog.option_messages} messages`],
                ["total", `${integer.format(catalog.total_instruments)} in ${catalog.total_messages} messages`],
                ["connections", catalog.connections_required],
                ["underlyings", `${catalog.index_underlyings} index, ${catalog.stock_underlyings} stock`],
                ["spot split", `${catalog.spot_index} index, ${catalog.spot_equity} equity`],
              ]}
            />
            <table>
              <caption>front expiry per underlying</caption>
              <thead>
                <tr>
                  <th scope="col">segment</th>
                  <th scope="col">symbol</th>
                  <th scope="col">expiry</th>
                  <th scope="col">contracts</th>
                </tr>
              </thead>
              <tbody>
                {catalog.chains.map((chain) => (
                  <tr key={`${chain.segment}:${chain.symbol}`}>
                    <td>{chain.segment}</td>
                    <td>{chain.symbol}</td>
                    <td>{chain.expiry}</td>
                    <td className="number">{integer.format(chain.contracts)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {catalog.dropped.length === 0 ? null : (
              <p className="muted">
                dropped for having no spot instrument: {catalog.dropped.join(", ")}
              </p>
            )}
          </>
        )}
      </Panel>

      <Panel title="Feed">
        <Facts
          rows={[
            ["connected", snapshot === null ? "—" : snapshot.feed.connected ? "yes" : "no"],
            ["subscribed", snapshot === null ? "—" : integer.format(snapshot.feed.subscribed)],
            ["connects", snapshot === null ? "—" : integer.format(snapshot.feed.connects)],
            ["disconnects", snapshot === null ? "—" : integer.format(snapshot.feed.disconnects)],
            ["frames", snapshot === null ? "—" : integer.format(snapshot.feed.frames)],
            ["bytes", snapshot === null ? "—" : integer.format(snapshot.feed.bytes)],
            [
              "postbacks",
              snapshot === null
                ? "—"
                : `${integer.format(snapshot.feed.postbacks_stored)} stored, ` +
                  `${integer.format(snapshot.feed.postbacks_rejected)} rejected, ` +
                  `${integer.format(snapshot.feed.postbacks_failed)} failed`,
            ],
          ]}
        />
      </Panel>

      <LoginPanel />

      <Timeline events={snapshot?.events ?? []} />
    </main>
  );
}
