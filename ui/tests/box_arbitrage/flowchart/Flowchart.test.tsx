import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import {
  Flowchart,
  edgeState,
  helperStatus,
  pollLabel,
  subscribeLabel,
} from "../../../src/box_arbitrage/flowchart/Flowchart";
import { armed } from "../../../src/panels/LivePipeline";
import { catalog, helper, pipeline, stage } from "../../support/factories";
import type { StageView } from "../../../src/types/api";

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
      entry.id === "spot_prices" ? { ...entry, status: "failed" as const } : entry,
    );
    expect(armed(broken)).toBe(false);
  });

  it("is disarmed when there is no pipeline at all", () => {
    expect(armed([])).toBe(false);
  });

  it("starts every stage idle, because no stage is reserved as not built any more", () => {
    const stages = pipeline().stages;
    expect(at(stages, "trading_engine").status).toBe("idle");
    expect(at(stages, "authenticate").status).toBe("idle");
  });
});


describe("the flowchart rail labels", () => {
  it("names a REST poll for spots, never a WebSocket connection", () => {
    expect(pollLabel(catalog())).toBe("REST · 215 spots · ride the quotes");
    expect(
      pollLabel(catalog()),
      "spot prices come from one REST call now, so the label must not claim a socket",
    ).not.toMatch(/WS|websocket|subscribe/i);
  });

  it("describes one connection carrying the whole universe in one shot", () => {
    expect(subscribeLabel(catalog())).toBe("one WS conn · 4945 in 51 messages");
    expect(
      subscribeLabel(catalog()),
      "there is no second connection; spots and legs go together",
    ).not.toMatch(/second/i);
  });

  it("says it is waiting rather than inventing numbers before the band runs", () => {
    expect(subscribeLabel(catalog({ planned_total: 0 }))).toBe(
      "one WS conn · awaiting the band",
    );
    expect(subscribeLabel(null)).toBe("one WS conn · awaiting the band");
    expect(pollLabel(null)).toBe("REST · spots ride the quotes");
  });
});

describe("the helper account card", () => {
  it("draws the helper beside the trading login with its own state in words", () => {
    const { container } = render(
      <Flowchart
        stages={pipeline().stages}
        catalog={null}
        helper={helper({ configured: true, state: "ready", detail: "logged in" })}
      />,
    );
    const card = container.querySelector('[data-stage="helper_account"]');
    expect(card?.getAttribute("data-status")).toBe("done");
    expect(card?.textContent).toContain("ready · shares quotes");
  });

  it("reads a refusal or a failed login as failed and a missing setup as blocked", () => {
    expect(helperStatus(helper({ state: "refused" }))).toBe("failed");
    expect(helperStatus(helper({ state: "failed" }))).toBe("failed");
    expect(helperStatus(helper({ state: "not_configured" }))).toBe("blocked");
    expect(helperStatus(helper({ state: "logging_in" }))).toBe("running");
  });
});
