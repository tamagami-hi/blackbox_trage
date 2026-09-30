import { memo } from "react";
import { Facts, Group, Panel } from "../components/Panel";
import { Pill, booleanTone, databaseTone } from "../components/Pill";
import { formatBytes, formatInteger, formatMillis } from "../components/Value";
import { useEngine, useStale } from "../stores/engine";
import type { FeedView, StalenessView } from "../types/api";

function recovery(feed: FeedView) {
  if (feed.retrying) {
    return "reconnecting now, with no wait";
  }
  if (feed.last_recovery_ms === null) {
    return feed.lost_at_ms === null
      ? "none: the feed has not been lost"
      : "lost, waiting for the first frame";
  }
  const slowest =
    feed.slowest_recovery_ms === null || feed.slowest_recovery_ms === feed.last_recovery_ms
      ? ""
      : `, worst ${formatMillis(feed.slowest_recovery_ms)}`;
  return `${formatInteger(feed.recoveries)} in ${formatMillis(feed.last_recovery_ms)}${slowest}`;
}

function staleness(view: StalenessView) {
  if (view.tracked === 0) {
    return <span className="value waiting">—</span>;
  }
  if (view.age_ms === null) {
    return `waiting on ${formatInteger(view.missing)}`;
  }
  if (view.missing === 0) {
    return formatMillis(view.age_ms);
  }
  return `${formatMillis(view.age_ms)} (${formatInteger(view.missing)} unheard)`;
}

export const FeedTelemetry = memo(function FeedTelemetry() {
  const snapshot = useEngine((store) => store.snapshot);
  const feedAgeMs = useEngine((store) => store.feedAgeMs);
  const silenceLimitMs = useEngine((store) => store.feedSilenceLimitMs);
  const stale = useStale();

  if (snapshot === null) {
    return (
      <Panel title="Feed telemetry" span={3}>
        <p className="muted">waiting for the engine</p>
      </Panel>
    );
  }

  const { feed, storage } = snapshot;
  const market = feed.market_data;
  const schedule = snapshot.market;
  const shut = schedule !== null && !schedule.feed_window_open;

  return (
    <Panel
      title="Feed telemetry"
      span={3}
      aside={
        <Pill
          tone={feed.connected ? (stale ? "warn" : "good") : shut ? "neutral" : "off"}
        >
          {feed.connected
            ? stale
              ? "stale"
              : "connected"
            : shut
              ? "closed for the day"
              : "disconnected"}
        </Pill>
      }
    >
      <Group label="Market feed">
        <Facts
          paired
          rows={[
            [
              "feed age",
              feedAgeMs === null ? (
                <span className="value waiting">—</span>
              ) : (
                formatMillis(feedAgeMs)
              ),
            ],
            [
              "silence limit",
              silenceLimitMs === null ? (
                <span className="value waiting">—</span>
              ) : (
                formatMillis(silenceLimitMs)
              ),
            ],
            ["received", formatBytes(feed.bytes)],
            ["generation", formatInteger(market.generation)],
            [
              "connects",
              `${formatInteger(feed.connects)} (${formatInteger(feed.disconnects)} dropped)`,
            ],
            ["recovery", recovery(feed)],
            [
              "closes in",
              schedule === null || shut ? (
                <span className="value waiting">—</span>
              ) : (
                schedule.until_feed_close
              ),
            ],
          ]}
        />
      </Group>

      <Group label="In the last second">
        <Facts
          paired
          rows={[
            [
              "instruments",
              `${formatInteger(market.updated_last_second)} of ${formatInteger(feed.subscribed)}`,
            ],
            ["updates", formatInteger(market.updates_last_second)],
            ["last frame", formatInteger(market.updates_this_tick)],
          ]}
        />
      </Group>

      <Group label="Across the whole universe">
        <Facts
          paired
          rows={[
            ["oldest activity", staleness(market.activity)],
            ["oldest book", staleness(market.books)],
            ["oldest spot (REST)", staleness(market.spot_quotes)],
            [
              "seen this sweep",
              `${formatInteger(market.sweep_seen)} of ${formatInteger(feed.subscribed)}`,
            ],
            ["sweeps completed", formatInteger(market.sweeps_completed)],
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
              "journal",
              <Pill tone={booleanTone(storage.activity_journal)}>
                {storage.activity_journal ? "writing" : "detached"}
              </Pill>,
            ],
            [
              "database",
              <Pill tone={databaseTone(storage.database)}>
                {storage.database_label}
              </Pill>,
            ],
          ]}
        />
      </Group>
    </Panel>
  );
});
