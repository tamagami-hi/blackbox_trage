import { describe, expect, it } from "vitest";
import { edgeState } from "../../src/flowchart/Flowchart";
import { armed } from "../../src/panels/TradingEngine";
import { pipeline, stage } from "../support/factories";
import type { StageView } from "../../src/types/api";

const at = (stages: StageView[], id: string): StageView =>
  stages.find((entry) => entry.id === id) as StageView;

describe("the pipeline flowchart", () => {
  it("animates only the edge between a finished stage and a running one", () => {
    const done = stage("authenticate", { status: "done" });
    const running = stage("token_cache", { status: "running" });
    const idle = stage("instrument_parse", { status: "idle" });

    expect(edgeState(done, running)).toBe("active");
    expect(edgeState(done, stage("token_cache", { status: "done" }))).toBe(
      "travelled",
    );
    expect(edgeState(done, idle)).toBe("untravelled");
    expect(edgeState(idle, running)).toBe("untravelled");
    expect(edgeState(stage("authenticate", { status: "failed" }), running)).toBe(
      "untravelled",
    );
  });

  it("leaves the trading engine disarmed while any upstream stage is unfinished", () => {
    const stages = pipeline().stages;
    expect(armed(stages)).toBe(false);

    const blockedUpstream = stages.map((entry) =>
      entry.id === "trading_engine" ? entry : { ...entry, status: "done" as const },
    );
    expect(
      armed(blockedUpstream),
      "every upstream stage done must arm it, even though the engine itself is blocked",
    ).toBe(true);
  });

  it("stays disarmed when a single upstream stage fails", () => {
    const stages = pipeline().stages.map((entry) =>
      entry.id === "trading_engine" ? entry : { ...entry, status: "done" as const },
    );
    const broken = stages.map((entry) =>
      entry.id === "spot_subscribe" ? { ...entry, status: "failed" as const } : entry,
    );
    expect(armed(broken)).toBe(false);
  });

  it("is disarmed when there is no pipeline at all", () => {
    expect(armed([])).toBe(false);
  });

  it("reports the reserved stages as blocked so they cannot look merely pending", () => {
    const stages = pipeline().stages;
    expect(at(stages, "spot_subscribe").status).toBe("blocked");
    expect(at(stages, "trading_engine").status).toBe("blocked");
    expect(at(stages, "authenticate").status).toBe("idle");
  });
});
