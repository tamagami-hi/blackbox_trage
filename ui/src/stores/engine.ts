import { useEffect, useState } from "react";
import { create } from "zustand";
import type { Snapshot, StreamFrame } from "../types/api";
import { api } from "../api/client";

export type Link =
  | "connecting"
  | "open"
  | "reconnecting"
  | "unavailable"
  | "not_ready";

export const STREAM_SILENCE_GRACE = 3;
export const STALE_CHECK_MS = 500;
export const FRONTEND_SAMPLES = 128;

export function percentile(samples: number[], rank: number): number | null {
  if (samples.length === 0) {
    return null;
  }
  const sorted = [...samples].sort((a, b) => a - b);
  const index = rank === 0 ? 0 : Math.ceil((rank * sorted.length) / 100) - 1;
  return sorted[Math.min(Math.max(index, 0), sorted.length - 1)] ?? null;
}

export interface EngineStore {
  snapshot: Snapshot | null;
  link: Link;
  synchronised: boolean;
  sequence: number | null;
  published: number | null;
  gaps: number;
  feedAgeMs: number | null;
  feedSilenceLimitMs: number | null;
  publishIntervalMs: number | null;
  heartbeatMs: number | null;
  receivedAt: number | null;
  readyReasons: string[];
  error: string | null;
  frontendSamples: number;
  frontendLastMs: number | null;
  frontendP50Ms: number | null;
  frontendP99Ms: number | null;

  connect: () => void;
  applyFrame: (frame: StreamFrame) => void;
  markReconnecting: () => void;
  resync: () => Promise<void>;
}

let source: EventSource | null = null;

export function closeStream() {
  source?.close();
  source = null;
}

export const streamSilenceMs = (
  publishIntervalMs: number | null,
  heartbeatMs: number | null = null,
): number => Math.max(publishIntervalMs ?? 250, heartbeatMs ?? 0) * STREAM_SILENCE_GRACE;

export const isStale = (
  store: Pick<
    EngineStore,
    | "link"
    | "synchronised"
    | "feedAgeMs"
    | "feedSilenceLimitMs"
    | "publishIntervalMs"
    | "heartbeatMs"
    | "receivedAt"
  >,
  now: number,
): boolean => {
  if (store.link !== "open" || !store.synchronised) {
    return true;
  }
  if (
    store.receivedAt !== null &&
    now - store.receivedAt > streamSilenceMs(store.publishIntervalMs, store.heartbeatMs)
  ) {
    return true;
  }
  if (store.feedAgeMs !== null && store.feedSilenceLimitMs !== null) {
    return store.feedAgeMs > store.feedSilenceLimitMs;
  }
  return false;
};

export const statusLabel = (link: Link, stale: boolean): string => {
  if (link === "unavailable") return "engine unavailable";
  if (link === "not_ready") return "engine not ready";
  if (link === "connecting") return "connecting";
  if (link === "reconnecting") return "reconnecting";
  return stale ? "data stale" : "live";
};

const INITIAL = {
  snapshot: null,
  link: "connecting" as Link,
  synchronised: false,
  sequence: null,
  published: null,
  gaps: 0,
  feedAgeMs: null,
  feedSilenceLimitMs: null,
  publishIntervalMs: null,
  heartbeatMs: null,
  receivedAt: null,
  readyReasons: [] as string[],
  error: null,
  frontendSamples: 0,
  frontendLastMs: null,
  frontendP50Ms: null,
  frontendP99Ms: null,
};

let frontendWindow: number[] = [];

export const useEngine = create<EngineStore>((set, get) => ({
  ...INITIAL,

  applyFrame: (frame) => {
    const previous = get().published;
    const gaps =
      previous !== null && frame.published > previous + 1
        ? get().gaps + 1
        : get().gaps;

    const arrived = Date.now();
    const delay = Math.max(arrived - frame.published_at_ms, 0);
    frontendWindow.push(delay);
    if (frontendWindow.length > FRONTEND_SAMPLES) {
      frontendWindow = frontendWindow.slice(-FRONTEND_SAMPLES);
    }

    set({
      frontendSamples: frontendWindow.length,
      frontendLastMs: delay,
      frontendP50Ms: percentile(frontendWindow, 50),
      frontendP99Ms: percentile(frontendWindow, 99),
      snapshot: frame.state,
      sequence: frame.sequence,
      published: frame.published,
      gaps,
      feedAgeMs: frame.feed_age_ms ?? null,
      feedSilenceLimitMs: frame.feed_silence_limit_ms,
      publishIntervalMs: frame.publish_interval_ms,
      heartbeatMs: frame.heartbeat_ms,
      receivedAt: arrived,
      readyReasons: frame.ready_reasons,
      link: frame.ready ? "open" : "not_ready",
      error: null,
    });
  },

  markReconnecting: () => {
    set({ link: "reconnecting", synchronised: false });
  },

  resync: async () => {
    try {
      const ready = await api.ready();
      set({
        readyReasons: ready.reasons,
        synchronised: true,
        link: ready.ready ? "open" : "not_ready",
      });
    } catch (cause) {
      set({ error: String(cause), link: "unavailable", synchronised: false });
    }
  },

  connect: () => {
    closeStream();
    const stream = new EventSource("/api/stream");
    source = stream;

    stream.onopen = () => {
      set({ link: "open", error: null });
      void get().resync();
    };

    stream.onmessage = (event) => {
      try {
        get().applyFrame(JSON.parse(event.data) as StreamFrame);
      } catch (cause) {
        set({ error: `unreadable frame: ${String(cause)}` });
      }
    };

    stream.onerror = () => {
      get().markReconnecting();
    };
  },
}));

export function useStale(): boolean {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), STALE_CHECK_MS);
    return () => window.clearInterval(timer);
  }, []);
  return useEngine((store) => isStale(store, Math.max(now, Date.now())));
}

export function useSpectator(): boolean {
  return useEngine((store) => store.snapshot?.telegram.console_master === false);
}

export interface FeedAge {
  stale: boolean;
  ageMs: number | null;
}

export function useFeedStale(): FeedAge {
  const ageMs = useEngine((store) => store.feedAgeMs);
  const limit = useEngine((store) => store.feedSilenceLimitMs);
  return { stale: ageMs !== null && limit !== null && ageMs > limit, ageMs };
}

export const resetEngine = () => {
  frontendWindow = [];
  useEngine.setState({ ...INITIAL });
};
