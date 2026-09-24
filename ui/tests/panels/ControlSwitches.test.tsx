import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { api } from "../../src/api/client";
import { ControlSwitches } from "../../src/panels/ControlSwitches";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { snapshot, toggle } from "../support/factories";

describe("the control switches", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("waits rather than inventing five off switches", () => {
    render(<ControlSwitches />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("disables a switch the engine says is unavailable and shows why", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          switches: [
            toggle("live_trading", {
              available: false,
              reason: "no order execution path exists yet",
            }),
          ],
        }),
      });
    });
    render(<ControlSwitches />);

    expect(screen.getByLabelText("live trading off")).toBeDisabled();
    expect(
      screen.getByText("no order execution path exists yet"),
      "an unavailable control must say why, not just refuse",
    ).toBeInTheDocument();
  });

  it("lets an unavailable switch that was left on be turned off", async () => {
    const setSwitch = vi
      .spyOn(api, "setSwitch")
      .mockResolvedValue({ applied: true, switch: toggle("live_trading") });
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          switches: [
            toggle("live_trading", {
              value: true,
              available: false,
              reason: "no order execution path exists yet",
            }),
          ],
        }),
      });
    });
    render(<ControlSwitches />);

    const stuck = screen.getByLabelText("live trading on");
    expect(stuck, "nothing can act on it, so off is the only way it may move").toBeEnabled();
    await act(async () => {
      stuck.click();
    });
    expect(setSwitch).toHaveBeenCalledWith("live_trading", false);
  });

  it("disables a locked switch even though it is available", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          switches: [
            toggle("live_trading", {
              value: true,
              available: true,
              locked: true,
              reason: "a live session is in progress; use the kill switch",
            }),
          ],
        }),
      });
    });
    render(<ControlSwitches />);
    expect(screen.getByLabelText("live trading on")).toBeDisabled();
  });

  it("sends the opposite of the current value when clicked", async () => {
    const setSwitch = vi
      .spyOn(api, "setSwitch")
      .mockResolvedValue({ applied: true, switch: toggle("kill_switch") });

    act(() => {
      useEngine.setState({
        snapshot: snapshot({ switches: [toggle("kill_switch", { value: false })] }),
      });
    });
    render(<ControlSwitches />);

    await act(async () => {
      screen.getByLabelText("kill switch off").click();
    });

    expect(setSwitch).toHaveBeenCalledWith("kill_switch", true);
  });

  it("surfaces a refusal from the engine instead of silently doing nothing", async () => {
    vi.spyOn(api, "setSwitch").mockRejectedValue(
      new Error('{"applied":false,"detail":"no order execution path exists yet"}'),
    );

    act(() => {
      useEngine.setState({
        snapshot: snapshot({ switches: [toggle("kill_switch", { value: false })] }),
      });
    });
    render(<ControlSwitches />);

    await act(async () => {
      screen.getByLabelText("kill switch off").click();
    });

    expect(
      await screen.findByText(/no order execution path exists yet/),
    ).toBeInTheDocument();
  });
});
