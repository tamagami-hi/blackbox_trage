import { describe, expect, it } from "vitest";
import { diagnosis } from "../../src/panels/LivePipeline";
import { nodeMeta } from "../../src/box_arbitrage/flowchart/Flowchart";
import { login, stage } from "../support/factories";

describe("where the start-up stands", () => {
  it("names the stage a login stopped at, with the engine's own reason and the login's error", () => {
    const stages = [
      stage("auto_login", { status: "done" }),
      stage("authenticate", { status: "failed", attempts: 3, detail: "TOTP rejected" }),
      stage("token_cache"),
    ];
    expect(diagnosis(stages, login({ attempts: 3, failures: 3, last_error: "invalid TOTP" }))).toBe(
      "stopped at authenticate: failed · TOTP rejected · 3 attempts · 3 of 3 login attempts failed · last login error: invalid TOTP",
    );
  });

  it("says a login is waiting for its window rather than failing", () => {
    const stages = [stage("auto_login", { status: "blocked" })];
    expect(diagnosis(stages, login({ waiting_for_window: "opens in 21h 12m" }))).toBe(
      "stopped at auto login: blocked · waiting for the login window: opens in 21h 12m",
    );
  });

  it("names the stage now running, and leaves the login out past it", () => {
    const stages = [
      stage("authenticate", { status: "done" }),
      stage("instrument_download", { status: "running" }),
    ];
    expect(diagnosis(stages, login({ last_error: "stale" }))).toBe(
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
    expect(nodeMeta(stage("authenticate", { status: "failed", attempts: 2 }))).toBe(
      "failed · 2 attempts",
    );
    expect(nodeMeta(stage("atm_band", { status: "idle" }))).toBe("idle");
  });
});
