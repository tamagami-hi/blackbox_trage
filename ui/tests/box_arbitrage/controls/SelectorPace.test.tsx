import { describe, expect, it } from "vitest";
import { paceLine } from "../../../src/box_arbitrage/controls/SetupControls";

describe("the selector's pace beside its setting (UNI-4)", () => {
  it("says it has not run before the first pass", () => {
    expect(paceLine(0, 0)).toBe("the selector has not run yet");
  });

  it("runs at the setting when Margin Sense's cover is shorter", () => {
    expect(paceLine(12_000, 3_300)).toBe("running every 12.0 s, as set");
  });

  it("says why when the cover of what a re-centre added stretches it", () => {
    expect(paceLine(88_000, 88_000)).toBe(
      "running every 88.0 s: Margin Sense needs 88.0 s to measure the boxes the last re-centre added",
    );
  });
});
