import { memo } from "react";
import { Facts, Group, Panel } from "../components/Panel";
import { Pill, booleanTone, databaseTone } from "../components/Pill";
import { formatBytes, formatInteger } from "../components/Value";
import { isStale, useEngine } from "../stores/engine";

export const FeedTelemetry = memo(function FeedTelemetry() {
  const snapshot = useEngine((store) => store.snapshot);
  const feedAgeMs = useEngine((store) => store.feedAgeMs);
  const stale = useEngine((store) =>
    isStale(
      {
        link: store.link,
        synchronised: store.synchronised,
        feedAgeMs: store.feedAgeMs,
        feedSilenceLimitMs: store.feedSilenceLimitMs,
        publishIntervalMs: store.publishIntervalMs,
        receivedAt: store.receivedAt,
      },
      Date.now(),
    ),
  );

  if (snapshot === null) {
    return (
      <Panel title="Feed telemetry" span={3}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const { catalog, feed, login, storage } = snapshot;
  const market = feed.market_data;
  const refused = market.unrouted + market.malformed + market.unsupported;

  return (
    <Panel
      title="Feed telemetry"
      span={3}
      aside={
        <Pill tone={feed.connected ? (stale ? "warn" : "good") : "off"}>
          {feed.connected ? (stale ? "stale" : "connected") : "disconnected"}
        </Pill>
      }
    >
      <Group label="Broker session">
        <Facts
          rows={[
            [
              "dhan login",
              <Pill tone={login.completed_at_ms === null ? (login.pending ? "busy" : "off") : "good"}>
                {login.completed_at_ms === null
                  ? login.pending
                    ? "in progress"
                    : "pending"
                  : "done"}
              </Pill>,
            ],
            ["attempts", `${formatInteger(login.attempts)} (${formatInteger(login.failures)} failed)`],
          ]}
        />
      </Group>

      <Group label="Market feed">
        <Facts
          rows={[
            ["frames", formatInteger(feed.frames)],
            ["bytes", formatBytes(feed.bytes)],
            [
              "feed age",
              feedAgeMs === null ? <span className="value waiting">—</span> : `${formatInteger(feedAgeMs)} ms`,
            ],
            ["disconnects", formatInteger(feed.disconnects)],
            ["connects", formatInteger(feed.connects)],
            [
              "subscribe requests",
              `${formatInteger(feed.subscribed)} sent in ${formatInteger(
                market.messages_sent,
              )} messages`,
            ],
          ]}
        />
      </Group>

      <Group label="Market data">
        <Facts
          rows={[
            ["connection generation", formatInteger(market.generation)],
            ["packets decoded", formatInteger(market.packets)],
            [
              "spots quoting",
              `${formatInteger(market.spots_live)} of ${formatInteger(
                catalog?.spot_instruments ?? 0,
              )}`,
            ],
            [
              "legs quoting",
              `${formatInteger(market.contracts_live)} of ${formatInteger(
                catalog?.band_subscribed ?? 0,
              )}`,
            ],
            [
              "legs with a book",
              `${formatInteger(market.depth_live)} of ${formatInteger(
                catalog?.band_subscribed ?? 0,
              )}`,
            ],
            [
              "packets refused",
              <span className={refused > 0 ? "error" : undefined}>
                {`${formatInteger(market.unrouted)} unrouted, ${formatInteger(
                  market.malformed,
                )} malformed, ${formatInteger(market.unsupported)} unsupported`}
              </span>,
            ],
            ["length mismatches", formatInteger(market.length_mismatch)],
          ]}
        />
      </Group>

      <Group label="Durability">
        <Facts
          rows={[
            [
              "postbacks",
              `${formatInteger(feed.postbacks_stored)} stored, ${formatInteger(
                feed.postbacks_rejected,
              )} rejected, ${formatInteger(feed.postbacks_failed)} failed`,
            ],
            [
              "activity journal",
              <Pill tone={booleanTone(storage.activity_journal)}>
                {storage.activity_journal ? "writing" : "detached"}
              </Pill>,
            ],
            [
              "database",
              <Pill tone={databaseTone(storage.database)}>{storage.database_label}</Pill>,
            ],
          ]}
        />
      </Group>
    </Panel>
  );
});
