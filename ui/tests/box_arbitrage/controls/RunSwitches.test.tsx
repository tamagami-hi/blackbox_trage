import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import { api } from "../../../src/api/client";
import { ControlSwitches } from "../../../src/panels/ControlSwitches";
import { RunSwitches } from "../../../src/box_arbitrage/controls/RunSwitches";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { snapshot, switches, toggle } from "../../support/factories";

describe("the run switches on the trade page", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("shows engine run, auto start and live trading and nothing else", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot({ switches: switches() }) });
    });
    render(<RunSwitches />);

    expect(screen.getByLabelText("engine run off")).toBeInTheDocument();
    expect(screen.getByLabelText("engine auto start off")).toBeInTheDocument();
    expect(screen.getByLabelText("live trading off")).toBeInTheDocument();
    expect(screen.queryByLabelText(/kill switch/)).not.toBeInTheDocument();
  });

  it("posts to the same route the master page does", async () => {
    const setSwitch = vi
      .spyOn(api, "setSwitch")
      .mockResolvedValue({ applied: true, switch: toggle("engine_run", { value: true }) });
    act(() => {
      useEngine.setState({ snapshot: snapshot({ switches: switches() }) });
    });
    render(<RunSwitches />);

    await act(async () => {
      screen.getByLabelText("engine run off").click();
    });

    expect(setSwitch).toHaveBeenCalledWith("engine_run", true);
  });

  it("reads one value for both pages, so they cannot disagree", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot({ switches: switches() }) });
    });
    const { container } = render(
      <>
        <div data-page="master">
          <ControlSwitches />
        </div>
        <div data-page="trade">
          <RunSwitches />
        </div>
      </>,
    );

    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          switches: switches().map((entry) =>
            entry.key === "engine_run"
              ? { ...entry, value: false, available: false, reason: "the sidecar is missing" }
              : entry,
          ),
        }),
      });
    });

    for (const page of ["master", "trade"]) {
      const scope = within(container.querySelector(`[data-page="${page}"]`) as HTMLElement);
      expect(scope.getByLabelText("engine run off")).toBeDisabled();
      expect(scope.queryByText(/the sidecar is missing/)).toBeNull();
    }
  });
});
