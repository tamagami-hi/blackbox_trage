import { memo } from "react";
import { Facts, Group, Panel } from "../components/Panel";
import { Pill, type Tone } from "../components/Pill";
import { formatInteger, formatMillis } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { DepthFeedView } from "../types/api";
import {
  booksLive,
  budgetRows,
  connectionLine,
  oldestBook,
  problems,
  socketsLine,
  spreadLine,
  updatesLine,
} from "./depthFigures";

function standing(depth: DepthFeedView): [Tone, string] {
  const open = depth.connections.filter((connection) => connection.open).length;
  if (depth.ceiling === 0) {
    return ["bad", "off for the session"];
  }
  if (open > 0) {
    const quiet = depth.connections.some((connection) => connection.quiet);
    return [depth.shed > 0 || quiet ? "warn" : "good", quiet ? "streaming, one quiet" : "streaming"];
  }
  return depth.wanted > 0 ? ["busy", "connecting"] : ["neutral", "idle"];
}

export const DepthFeed = memo(function DepthFeed() {
  const snapshot = useEngine((store) => store.snapshot);

  if (snapshot === null) {
    return (
      <Panel title="20-level depth" span={3}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const depth = snapshot.feed.depth;
  const market = snapshot.feed.market_data;
  const [tone, label] = standing(depth);
  const faults = problems(market, depth);
  const latency = depth.latency;

  return (
    <Panel title="20-level depth" span={3} aside={<Pill tone={tone}>{label}</Pill>}>
      <Facts
        paired
        rows={[
          ["sockets", socketsLine(depth)],
          ["contracts", `${formatInteger(depth.placed)} of ${formatInteger(depth.wanted)} placed`],
          ["books live", booksLive(depth, market)],
          ["updates a second", updatesLine(depth)],
          ["oldest book", oldestBook(depth)],
          ["first book", spreadLine(latency.first_book, "worst")],
        ]}
      />

      {faults.length === 0 ? null : (
        <Group label="Problems">
          <Facts paired rows={faults} />
        </Group>
      )}

      <details className="more">
        <summary>more</summary>
        <Group label="Each socket">
          <Facts
            rows={depth.connections.map((connection, at) => [
              `socket ${at + 1}`,
              connectionLine(connection),
            ])}
          />
        </Group>
        <Group label="Latency, p50 · p99 or worst">
          <Facts
            paired
            rows={[
              ["connect", spreadLine(latency.connect, "worst")],
              ["frame gap", spreadLine(latency.frame_gap, "p99")],
              ["decode", spreadLine(latency.decode, "p99")],
              ["apply", spreadLine(latency.apply, "p99")],
              [
                "last recovery",
                depth.last_recovery_ms === null ? "—" : formatMillis(depth.last_recovery_ms),
              ],
            ]}
          />
        </Group>
        <Group label="Packets">
          <Facts
            paired
            rows={[
              ["routed", formatInteger(market.deep_routed)],
              ["superseded", formatInteger(market.deep_superseded)],
              [
                "next socket at",
                depth.sockets >= depth.ceiling
                  ? "—"
                  : `${formatInteger(depth.next_socket_at)} contracts`,
              ],
            ]}
          />
        </Group>
        <Group label="Dhan's five websockets">
          <Facts rows={budgetRows(snapshot.feed.sockets)} />
        </Group>
      </details>
    </Panel>
  );
});
