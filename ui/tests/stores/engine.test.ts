import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  isStale,
  resetEngine,
  statusLabel,
  streamSilenceMs,
  useEngine,
} from "../../src/stores/engine";
import { api } from "../../src/api/client";
import { StubEventSource } from "../support/setup";
import { frame, readiness } from "../support/factories";

describe("connection status", () => {
  beforeEach(resetEngine);

  it("reports every state the operator has to tell apart", () => {
    expect(statusLabel("connecting", false)).toBe("connecting");
    expect(statusLabel("reconnecting", false)).toBe("reconnecting");
    expect(statusLabel("unavailable", false)).toBe("engine unavailable");
    expect(statusLabel("not_ready", false)).toBe("engine not ready");
    expect(statusLabel("open", false)).toBe("live");
    expect(statusLabel("open", true)).toBe("data stale");
  });

  it("treats anything other than an open synchronised stream as stale", () => {
    const now = 1_000_000;
    const base = {
      feedAgeMs: 10,
      feedSilenceLimitMs: 40_000,
      publishIntervalMs: 250,
      heartbeatMs: null,
      receivedAt: now,
    };

    expect(isStale({ link: "open", synchronised: true, ...base }, now)).toBe(false);
    expect(isStale({ link: "reconnecting", synchronised: true, ...base }, now)).toBe(true);
    expect(isStale({ link: "unavailable", synchronised: true, ...base }, now)).toBe(true);
    expect(isStale({ link: "not_ready", synchronised: true, ...base }, now)).toBe(true);
    expect(
      isStale({ link: "open", synchronised: false, ...base }, now),
      "an unsynchronised stream has not proven itself yet",
    ).toBe(true);
  });

  it("uses the server's own silence limit rather than inventing one", () => {
    const now = 1_000_000;
    const within = {
      link: "open" as const,
      synchronised: true,
      receivedAt: now,
      publishIntervalMs: 250,
      heartbeatMs: null,
      feedAgeMs: 39_999,
      feedSilenceLimitMs: 40_000,
    };

    expect(isStale(within, now)).toBe(false);
    expect(isStale({ ...within, feedAgeMs: 40_001 }, now)).toBe(true);
    expect(
      isStale({ ...within, feedAgeMs: 40_001, feedSilenceLimitMs: 90_000 }, now),
      "a different server limit changes the verdict, so the rule is not hardcoded here",
    ).toBe(false);
  });

  it("derives stream silence from the publish interval the server declared", () => {
    expect(streamSilenceMs(250)).toBe(750);
    expect(streamSilenceMs(50)).toBe(150);
    expect(
      streamSilenceMs(null),
      "before the first frame there is no declared interval, so fall back to the documented default",
    ).toBe(750);
    expect(
      streamSilenceMs(250, 1_000),
      "an idle engine publishes only at its heartbeat, so the grace covers that instead",
    ).toBe(3_000);
  });

  it("goes stale when the stream itself stops delivering", () => {
    const now = 1_000_000;
    const store = {
      link: "open" as const,
      synchronised: true,
      feedAgeMs: 10,
      feedSilenceLimitMs: 40_000,
      publishIntervalMs: 250,
      heartbeatMs: null,
      receivedAt: now - 751,
    };
    expect(
      isStale(store, now),
      "the last frame claimed to be fresh, but nothing has arrived since",
    ).toBe(true);
  });
});

describe("stream frames", () => {
  beforeEach(resetEngine);

  it("records the freshness metadata the frame carries", () => {
    useEngine.getState().applyFrame(frame());

    const state = useEngine.getState();
    expect(state.sequence).toBe(1);
    expect(state.feedAgeMs).toBe(40);
    expect(state.feedSilenceLimitMs).toBe(40_000);
    expect(state.publishIntervalMs).toBe(250);
    expect(state.link).toBe("open");
    expect(state.receivedAt).not.toBeNull();
  });

  it("keeps the engine's change counter without treating coalescing as loss", () => {
    const engine = useEngine.getState();
    engine.applyFrame(frame({ published: 1, sequence: 10 }));
    expect(useEngine.getState().gaps).toBe(0);

    engine.applyFrame(frame({ published: 2, sequence: 11 }));
    expect(useEngine.getState().gaps, "consecutive frames are not a gap").toBe(0);

    engine.applyFrame(frame({ published: 3, sequence: 8_400 }));
    const state = useEngine.getState();
    expect(
      state.gaps,
      "the engine changes state thousands of times a second and publishes four, so a skipped \
       sequence is coalescing working, not a dropped frame",
    ).toBe(0);
    expect(state.sequence, "the change counter is still reported").toBe(8_400);
  });

  it("counts a dropped publication without discarding the newer state", () => {
    const engine = useEngine.getState();
    engine.applyFrame(frame({ published: 1, sequence: 10 }));
    engine.applyFrame(frame({ published: 4, sequence: 5_000 }));

    const state = useEngine.getState();
    expect(
      state.gaps,
      "publications are numbered one per frame, so a skip there is a frame the browser never saw",
    ).toBe(1);
    expect(state.published).toBe(4);
    expect(state.snapshot).not.toBeNull();
  });

  it("treats a missing feed age as unknown rather than zero", () => {
    useEngine.getState().applyFrame(frame({ feed_age_ms: undefined }));
    expect(
      useEngine.getState().feedAgeMs,
      "no frame has arrived yet, which is not the same as a fresh one",
    ).toBeNull();
  });

  it("surfaces an unreadable frame instead of throwing", () => {
    useEngine.getState().connect();
    const stream = StubEventSource.latest();

    stream.emitRaw("{not json");

    expect(useEngine.getState().error).toContain("unreadable frame");
  });
});

describe("connect and reconnect", () => {
  beforeEach(resetEngine);

  it("opens the stream on a relative path so it is always same origin", () => {
    useEngine.getState().connect();
    expect(
      StubEventSource.latest().url,
      "an absolute URL would need CORS and would break behind the domain",
    ).toBe("/api/stream");
  });

  it("closes the previous stream before opening another", () => {
    useEngine.getState().connect();
    const first = StubEventSource.latest();
    useEngine.getState().connect();

    expect(first.closed).toBe(true);
    expect(StubEventSource.instances).toHaveLength(2);
  });

  it("drops out of synchronised as soon as the stream errors", () => {
    useEngine.getState().applyFrame(frame());
    useEngine.setState({ synchronised: true });

    useEngine.getState().markReconnecting();

    const state = useEngine.getState();
    expect(state.link).toBe("reconnecting");
    expect(
      state.synchronised,
      "a reconnecting stream cannot be trusted until it resynchronises",
    ).toBe(false);
  });

  it("resynchronises over the readiness route before trusting the display", async () => {
    const ready = vi.spyOn(api, "ready").mockResolvedValue(readiness());

    await useEngine.getState().resync();

    expect(ready).toHaveBeenCalled();
    const state = useEngine.getState();
    expect(state.synchronised).toBe(true);
    expect(state.link).toBe("open");
    expect(state.readyReasons).toEqual([]);
  });

  it("shows the engine's own reasons when it is not ready", async () => {
    vi.spyOn(api, "ready").mockResolvedValue(
      readiness({
        ready: false,
        phase: "auth failed",
        detail: "missing DHAN_CLIENT_ID",
        reasons: [
          "the broker rejected authentication",
          "the engine is not in a ready phase",
        ],
        catalog_loaded: false,
        feed_connected: false,
        feed_age_ms: null,
      }),
    );

    await useEngine.getState().resync();

    const state = useEngine.getState();
    expect(state.link).toBe("not_ready");
    expect(state.readyReasons).toEqual([
      "the broker rejected authentication",
      "the engine is not in a ready phase",
    ]);
  });

  it("reports the engine unavailable when the resync cannot reach it", async () => {
    vi.spyOn(api, "ready").mockRejectedValue(new Error("Failed to fetch"));

    await useEngine.getState().resync();

    const state = useEngine.getState();
    expect(state.link).toBe("unavailable");
    expect(state.synchronised).toBe(false);
    expect(state.error).toContain("Failed to fetch");
  });
});

describe("readiness in every frame (CON-4)", () => {
  beforeEach(resetEngine);

  it("keeps the engine not ready for as long as the frames say so, with their reasons", () => {
    const engine = useEngine.getState();
    engine.applyFrame(
      frame({ ready: false, ready_reasons: ["the market feed is not connected"] }),
    );
    expect(useEngine.getState().link).toBe("not_ready");
    engine.applyFrame(
      frame({ published: 2, ready: false, ready_reasons: ["the market feed is not connected"] }),
    );
    expect(useEngine.getState().link).toBe("not_ready");
    expect(useEngine.getState().readyReasons).toEqual(["the market feed is not connected"]);

    engine.applyFrame(frame({ published: 3 }));
    expect(useEngine.getState().link).toBe("open");
    expect(useEngine.getState().readyReasons).toEqual([]);
  });
});
