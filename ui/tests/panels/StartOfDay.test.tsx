import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { StartOfDay, stepTime } from "../../src/panels/StartOfDay";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { pipeline, snapshot, stage } from "../support/factories";

describe("the start-of-day stepper", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("lists every stage in order with how many are done", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          pipeline: pipeline({
            stages: [
              stage("authenticate", { status: "done", attempts: 2 }),
              stage("instrument_download", { status: "running" }),
            ],
          }),
        }),
      });
    });
    render(<StartOfDay />);
    expect(screen.getByText("1 of 2 done")).toBeInTheDocument();
    const steps = screen.getAllByRole("listitem");
    expect(steps.map((step) => step.getAttribute("data-status"))).toEqual(["done", "running"]);
    expect(steps[0]?.textContent).toContain("2 attempts");
  });

  it("gives a stage's finish and duration, its start, or its status", () => {
    expect(stepTime(stage("authenticate", { status: "idle" }))).toBe("idle");
    expect(
      stepTime(stage("authenticate", { status: "done", finished_at_ms: 0, duration_ms: 1_500 })),
    ).toContain("1.50 s");
  });
});
