import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LoginPanel } from "../../src/components/LoginPanel";
import { api } from "../../src/api/client";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { login, snapshot } from "../support/factories";

describe("the Dhan login panel", () => {
  beforeEach(resetEngine);

  it("says the seed is missing so an unattended login is known to be impossible", () => {
    useEngine.setState({
      snapshot: snapshot({ login: login({ totp_configured: false }) }),
    });

    render(<LoginPanel />);

    expect(screen.getByText("not configured")).toBeInTheDocument();
  });

  it("offers the consent link only once the engine has published one", () => {
    useEngine.setState({ snapshot: snapshot({ login: login() }) });
    const { unmount } = render(<LoginPanel />);
    expect(screen.queryByRole("link")).toBeNull();
    unmount();

    useEngine.setState({
      snapshot: snapshot({
        login: login({
          pending: true,
          consent_url: "https://auth.dhan.co/login/consentApp-login?consentAppId=abc",
        }),
      }),
    });
    render(<LoginPanel />);

    const link = screen.getByRole("link");
    expect(link).toHaveAttribute(
      "href",
      "https://auth.dhan.co/login/consentApp-login?consentAppId=abc",
    );
    expect(
      link,
      "a consent URL is a capability, so it must not leak through a referer header",
    ).toHaveAttribute("rel", expect.stringContaining("noreferrer"));
  });

  it("refuses to start a second login while one is pending", () => {
    useEngine.setState({ snapshot: snapshot({ login: login({ pending: true }) }) });
    render(<LoginPanel />);
    expect(screen.getByRole("button")).toBeDisabled();
  });

  it("asks the engine for a fresh login when pressed", async () => {
    const requested = vi
      .spyOn(api, "requestLogin")
      .mockResolvedValue({ requested: true, detail: "started" });
    useEngine.setState({ snapshot: snapshot({ login: login() }) });

    render(<LoginPanel />);
    await userEvent.click(screen.getByRole("button"));

    expect(requested).toHaveBeenCalledOnce();
  });

  it("surfaces a refusal instead of pretending the login started", async () => {
    vi.spyOn(api, "requestLogin").mockRejectedValue(
      new Error('{"requested":false,"detail":"a Dhan login is already in progress"}'),
    );
    useEngine.setState({ snapshot: snapshot({ login: login() }) });

    render(<LoginPanel />);
    await userEvent.click(screen.getByRole("button"));

    expect(
      await screen.findByText(/already in progress/),
    ).toBeInTheDocument();
  });
});
