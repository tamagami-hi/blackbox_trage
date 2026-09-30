import { memo } from "react";
import { Facts, Group, Panel } from "../components/Panel";
import { Pill, type Tone } from "../components/Pill";
import { formatBytes, formatInteger } from "../components/Value";
import { useEngine } from "../stores/engine";
import type { DepthFeedView, SocketRow } from "../types/api";
import {
  booksLive,
  connectionLine,
  diagnostics,
  lastRecovery,
  oldestBook,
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

function describe(row: SocketRow): string {
  const slot = row.counts === 0 ? "slot free" : `counts ${formatInteger(row.counts)}`;
  if (row.held_ms_left === null) {
    return `${row.standing}, ${slot}`;
  }
  return `${row.standing}, ${slot}, a lost connection counted for another ${formatInteger(
    Math.ceil(row.held_ms_left / 1000),
  )}s`;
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
  const sockets = snapshot.feed.sockets;
  const market = snapshot.feed.market_data;
  const [tone, label] = standing(depth);
  const open = depth.connections.filter((connection) => connection.open).length;
  const faults = diagnostics(market, depth);
  const latency = depth.latency;

  return (
    <Panel title="20-level depth" span={3} aside={<Pill tone={tone}>{label}</Pill>}>
      <Group label="Key figures">
        <Facts
          paired
          rows={[
            [
              "open",
              `${formatInteger(open)} of ${formatInteger(depth.ceiling)} this mode allows (${formatInteger(
                depth.max_connections,
              )} at most)`,
            ],
            ["books live", booksLive(depth, market)],
            ["updates a second", updatesLine(depth, market)],
            ["oldest book", oldestBook(depth)],
            ["last recovery", lastRecovery(depth)],
          ]}
        />
      </Group>

      <Group label="Connections">
        <Facts
          paired
          rows={[
            [
              "next socket at",
              depth.sockets >= depth.ceiling
                ? "none: every socket this mode allows is planned"
                : `${formatInteger(depth.next_socket_at)} contracts wanted, one box short of what ${formatInteger(
                    depth.sockets,
                  )} carry`,
            ],
            [
              "contracts",
              `${formatInteger(depth.placed)} on the feed of ${formatInteger(depth.wanted)} wanted`,
            ],
            ["received", formatBytes(depth.bytes)],
            [
              "given up",
              depth.shed === 0
                ? "none"
                : `${formatInteger(depth.shed)} after code ${depth.last_shed_code ?? "?"}`,
            ],
          ]}
        />
      </Group>

      <Group label="Each connection">
        <Facts
          rows={depth.connections.map((connection, at) => [
            `connection ${at + 1}`,
            connectionLine(connection),
          ])}
        />
      </Group>

      <Group label="Latency">
        <Facts
          rows={[
            [
              "first book after subscribe",
              spreadLine(latency.first_book, "worst", "no book has completed yet"),
            ],
            ["connect", spreadLine(latency.connect, "worst", "no depth socket has opened yet")],
            ["frame gap", spreadLine(latency.frame_gap, "p99", "fewer than two frames yet")],
            ["decode a frame", spreadLine(latency.decode, "p99", "no frame decoded yet")],
            ["apply to the books", spreadLine(latency.apply, "p99", "nothing applied yet")],
          ]}
        />
      </Group>

      <Group label="Packets">
        <Facts
          paired
          rows={[
            ...(market.deep_packets === 0
              ? []
              : [["taken by the frame loop", formatInteger(market.deep_packets)] as [string, string]]),
            ["routed", formatInteger(market.deep_routed)],
            [
              "superseded waiting",
              market.deep_superseded === 0
                ? "none: no packet was replaced before the book read it"
                : `${formatInteger(market.deep_superseded)} replaced by a newer side of the same book`,
            ],
            ...faults,
          ]}
        />
      </Group>

      <Group label="Dhan's websocket budget">
        <Facts
          rows={[
            [
              "counted",
              `${formatInteger(sockets.counted)} of ${formatInteger(sockets.ceiling)}; a socket lost without a clean close counts for ${formatInteger(
                Math.round(sockets.held_millis / 1000),
              )}s (${sockets.held_evidence})`,
            ],
            ...sockets.rows.map((row): [string, string] => [row.socket, describe(row)]),
            [
              "gave way",
              sockets.gave_way === 0
                ? "none: no depth socket has been asked to close for a reconnect"
                : `${formatInteger(sockets.gave_way)} depth socket(s) asked to close${
                    sockets.giving_way.length === 0
                      ? ""
                      : `, ${sockets.giving_way.map((slot) => `slot ${slot}`).join(" and ")} now`
                  }`,
            ],
            [
              "closes unconfirmed",
              sockets.unconfirmed_closes === 0
                ? "none: every close confirmed inside its two seconds"
                : `${formatInteger(sockets.unconfirmed_closes)} counted as held instead, so the next socket gave way`,
            ],
            [
              "waits",
              sockets.waits === 0
                ? "none: no reconnect has had to wait for a slot"
                : `${formatInteger(sockets.waits)} reconnect(s) waited for a slot`,
            ],
          ]}
        />
      </Group>
    </Panel>
  );
});
