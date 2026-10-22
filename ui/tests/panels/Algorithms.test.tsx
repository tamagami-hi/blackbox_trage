import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { api } from "../../src/api/client";
import { Algorithms, pnlLine } from "../../src/panels/Algorithms";
import { resetEngine, useEngine } from "../../src/stores/engine";
import type { AlgorithmView } from "../../src/types/api";
import { algorithmView, snapshot, telegramView } from "../support/factories";

function show(view: AlgorithmView, spectator = false) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        algorithms: [view],
        telegram: telegramView({ console_master: !spectator }),
      }),
    });
  });
  render(<Algorithms />);
  return within(screen.getByRole("radiogroup", { name: `${view.label} mode` }));
}

describe("the algorithms panel", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("waits rather than drawing a card the engine did not send", () => {
    render(<Algorithms />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("selects exactly one mode and draws live as the dangerous one", () => {
    const pair = show(algorithmView({ mode: "live", effective: "armed" }));
    const radios = pair.getAllByRole("radio");
    expect(radios).toHaveLength(2);
    expect(radios.filter((radio) => radio.getAttribute("aria-checked") === "true")).toHaveLength(1);
    expect(pair.getByRole("radio", { name: "live" })).toHaveAttribute("aria-checked", "true");
    expect(pair.getByRole("radio", { name: "live" })).toHaveAttribute("data-danger", "true");
    expect(pair.getByRole("radio", { name: "paper" })).toHaveAttribute("data-danger", "false");
  });

  it("asks the engine for live and never decides it itself", () => {
    const setMode = vi
      .spyOn(api, "setAlgorithmMode")
      .mockResolvedValue({ applied: true });
    const pair = show(algorithmView());
    fireEvent.click(pair.getByRole("radio", { name: "live" }));
    expect(setMode).toHaveBeenCalledWith("box_arbitrage", "live");
    fireEvent.click(pair.getByRole("radio", { name: "paper" }));
    expect(setMode).toHaveBeenCalledTimes(1);
  });

  it("selects neither mode and offers neither while the algorithm is off", () => {
    const pair = show(
      algorithmView({
        on: false,
        effective: "off",
        state: "off",
        pages: [],
        mode_refusal: "switch the algorithm on first",
      }),
    );
    for (const radio of pair.getAllByRole("radio")) {
      expect(radio).toHaveAttribute("aria-checked", "false");
      expect(radio).toBeDisabled();
    }
    expect(screen.queryByText("controls · telemetry")).toBeNull();
  });

  it("disables a switch that cannot move and shows the engine's reason", () => {
    const locked =
      "locked from 08:45 to 15:45 IST on a trading day: choose the day's algorithms outside it";
    show(algorithmView({ on_refusal: locked }));
    const toggle = screen.getByLabelText("box arbitrage on");
    expect(toggle).toBeDisabled();
    expect(toggle).toHaveAttribute("title", locked);
    expect(screen.getByText(locked)).toHaveClass("muted");
  });

  it("refuses only the mode the engine refuses, never the selected one", () => {
    const refusal = "the kill switch is engaged";
    const pair = show(algorithmView({ mode_refusal: refusal }));
    expect(pair.getByRole("radio", { name: "live" })).toBeDisabled();
    expect(pair.getByRole("radio", { name: "live" })).toHaveAttribute("title", refusal);
    expect(pair.getByRole("radio", { name: "paper" })).toHaveAttribute("aria-checked", "true");
  });

  it("changes nothing in spectator", () => {
    const pair = show(algorithmView(), true);
    expect(screen.getByLabelText("box arbitrage on")).toBeDisabled();
    for (const radio of pair.getAllByRole("radio")) {
      expect(radio).toBeDisabled();
    }
  });

  it("keeps paper and live apart and reads flat with nothing held", () => {
    expect(pnlLine(algorithmView())).toBe("flat");
    expect(
      pnlLine(
        algorithmView({
          holds: { paper: 2, live: 1 },
          pnl: { paper: "1240.00", live: "-310.50" },
        }),
      ),
    ).toBe("paper 1240.00 · live -310.50");
    expect(
      pnlLine(algorithmView({ holds: { paper: 1, live: 0 }, pnl: { paper: null, live: "0.00" } })),
    ).toBe("paper not priced · live flat");
  });
});
