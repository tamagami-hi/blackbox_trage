import { describe, expect, it } from "vitest";
import { diagnosis } from "../../src/panels/LivePipeline";
import { nodeMeta } from "../../src/box_arbitrage/flowchart/Flowchart";
import { stage, token } from "../support/factories";

describe("where the start-up stands", () => {
  it("names the stage a token fetch stopped at, with the engine's reason and the fetch's error", () => {
    const stages = [
      stage("token_fetch", { status: "failed", attempts: 3, detail: "unauthorized" }),
      stage("token_cache"),
    ];
    expect(
      diagnosis(stages, token({ attempts: 3, failures: 3, last_error: "check the seed" })),
    ).toBe(
      "stopped at token fetch: failed · unauthorized · 3 attempts · 3 of 3 token fetches failed · last token error: check the seed",
    );
  });

  it("says the fetch is waiting for 08:30 rather than failing", () => {
    const stages = [stage("token_fetch", { status: "blocked" })];
    expect(diagnosis(stages, token({ waiting_for_fetch: "1h 12m" }))).toBe(
      "stopped at token fetch: blocked · waiting for the token fetch: 1h 12m",
    );
  });

  it("names the stage now running, and leaves the token out past it", () => {
    const stages = [
      stage("token_fetch", { status: "done" }),
      stage("instrument_download", { status: "running" }),
    ];
    expect(diagnosis(stages, token({ last_error: "stale" }))).toBe(
      "now at instrument download: running",
    );
  });

  it("says every stage is done once only the trading engine remains", () => {
    const stages = [
      stage("option_subscribe", { status: "done" }),
      stage("trading_engine", { status: "running" }),
    ];
    expect(diagnosis(stages, null)).toBe(
      "every start-up stage is done; the trading engine is running",
    );
  });
});

describe("each stage's caption", () => {
  it("gives a finished stage its time and duration, a failed one its attempts", () => {
    expect(
      nodeMeta(stage("token_cache", { status: "done", finished_at_ms: 0, duration_ms: 427 })),
    ).toMatch(/^\d{2}:\d{2}:\d{2}.* · 427 ms$/);
    expect(nodeMeta(stage("token_fetch", { status: "failed", attempts: 2 }))).toBe(
      "failed · 2 attempts",
    );
    expect(nodeMeta(stage("atm_band", { status: "idle" }))).toBe("idle");
  });
});
