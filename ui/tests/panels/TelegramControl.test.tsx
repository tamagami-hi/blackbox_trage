import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { api } from "../../src/api/client";
import { ControlSwitches } from "../../src/panels/ControlSwitches";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { snapshot, telegramView, toggle } from "../support/factories";

const ENROLMENT = {
  uri: "otpauth://totp/blackbox_trage:engine?secret=ABC",
  secret: "JBSWY3DPEHPK3PXP",
  svg: '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
};

describe("telegram control on the console", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("shows who holds control as a label, never as a control", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot({ telegram: telegramView({ master: true }) }) });
    });
    render(<ControlSwitches />);

    expect(screen.getByLabelText("telegram standing").textContent).toBe("telegram: master");
    expect(
      screen.queryByRole("button", { name: /master|spectator/ }),
      "master and spectator are switched from Telegram only",
    ).toBeNull();
  });

  it("shows the enrolment QR and key once, and hides them for good when dismissed", async () => {
    const enrol = vi
      .spyOn(api, "enrolTelegram")
      .mockResolvedValue({ enrolled: true, enrolment: ENROLMENT });
    act(() => {
      useEngine.setState({ snapshot: snapshot() });
    });
    render(<ControlSwitches />);

    await act(async () => {
      screen.getByRole("button", { name: "show authenticator QR once" }).click();
    });
    expect(enrol).toHaveBeenCalledOnce();
    expect(screen.getByAltText("authenticator enrolment QR")).toBeInTheDocument();
    expect(screen.getByText(ENROLMENT.secret)).toBeInTheDocument();

    await act(async () => {
      screen.getByRole("button", { name: "scanned, hide it" }).click();
    });
    expect(screen.queryByText(ENROLMENT.secret)).toBeNull();
  });

  it("asks before resetting an enrolled authenticator", async () => {
    const reset = vi
      .spyOn(api, "resetTelegram")
      .mockResolvedValue({ enrolled: true, enrolment: ENROLMENT });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    act(() => {
      useEngine.setState({
        snapshot: snapshot({ telegram: telegramView({ code_enrolled: true }) }),
      });
    });
    render(<ControlSwitches />);

    await act(async () => {
      screen.getByRole("button", { name: "reset authenticator" }).click();
    });
    expect(confirm).toHaveBeenCalledOnce();
    expect(reset, "a declined confirmation must not rotate the seed").not.toHaveBeenCalled();
  });

  it("locks a deactivated kill switch that is on, because its only move would add risk", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          switches: [
            toggle("kill_switch", {
              value: true,
              available: false,
              deactivated: true,
              reason: "deactivated from Telegram",
            }),
          ],
        }),
      });
    });
    render(<ControlSwitches />);

    expect(screen.getByLabelText("kill switch on")).toBeDisabled();
    expect(screen.getByText("deactivated")).toBeInTheDocument();
  });
});
