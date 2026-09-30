import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import { LatencyUniverse } from "../../src/panels/LatencyUniverse";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { measurement, metrics, snapshot } from "../support/factories";

function withLatency(overrides: Parameters<typeof metrics>[0] = {}) {
  act(() => {
    useEngine.setState({ snapshot: snapshot({ metrics: metrics(overrides) }) });
  });
}

describe("the latency universe", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("groups every row under its stage, in the order the stream flows", () => {
    withLatency();
    render(<LatencyUniverse />);

    const stages = screen
      .getAllByRole("rowheader")
      .map((cell) => cell.textContent);
    expect(stages).toEqual([
      "Feed",
      "Selector",
      "Margin Sense",
      "Watcher",
      "Pre-trade quote",
      "Executioner",
      "Console",
      "End to end",
    ]);
    const quote = screen.getByText("Pre-trade quote").closest("tbody") as HTMLElement;
    expect(
      within(quote).getByText("Dhan's quote round trip, spots riding"),
      "the round trip is measured apart when the spots ride, so their cost shows",
    ).toBeInTheDocument();
    const ends = screen.getByText("End to end").closest("tbody") as HTMLElement;
    expect(within(ends).getByText("tick to signal")).toBeInTheDocument();
    expect(within(ends).getByText("tick to established")).toBeInTheDocument();
  });

  it("reads the margin sweep as a measurement like every other stage", () => {
    withLatency();
    render(<LatencyUniverse />);

    const row = screen.getByText("full sweep").closest("tr");
    expect(row).not.toBeNull();
    expect(within(row as HTMLElement).queryByText(/not built/)).not.toBeInTheDocument();
  });

  it("shows the engine's own selector and margin round-trip timings", () => {
    const base = metrics();
    withLatency({
      latency: {
        ...base.latency,
        selector_pass: measurement("selector pass", {
          last: { value: 420, capability: "built" },
          samples: 12,
        }),
        margin_call: measurement("one box round trip", {
          last: { value: 61_000, capability: "built" },
          samples: 3,
        }),
      },
    });
    render(<LatencyUniverse />);

    const selector = screen.getByText("selector pass").closest("tr") as HTMLElement;
    expect(within(selector).getByText("420 µs")).toBeInTheDocument();
    expect(within(selector).getByText("12")).toBeInTheDocument();
    const margin = screen.getByText("one box round trip").closest("tr") as HTMLElement;
    expect(within(margin).getByText("61.0 ms")).toBeInTheDocument();
  });
});
