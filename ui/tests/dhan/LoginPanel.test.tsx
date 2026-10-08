import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LoginPanel } from "../../src/dhan/LoginPanel";
import { api } from "../../src/api/client";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { login, snapshot, switches, toggle } from "../support/factories";

const manual = () => screen.getByRole("button", { name: /Start a fresh login/ });
const automated = () => screen.getByRole("button", { name: /Run automated login/ });
const cachedButton = () => screen.getByRole("button", { name: /cached authentication/i });

const automationOn = () =>
  switches().map((entry) =>
    entry.key === "broker_automated_login"
      ? toggle("broker_automated_login", { value: true })
      : entry,
  );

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

  it("refuses to start either login while one is pending", () => {
    useEngine.setState({ snapshot: snapshot({ login: login({ pending: true }) }) });
    render(<LoginPanel />);
    expect(manual()).toBeDisabled();
    expect(automated()).toBeDisabled();
  });

  it("asks the engine for a fresh manual login when pressed", async () => {
    const requested = vi
      .spyOn(api, "requestLogin")
      .mockResolvedValue({ requested: true, detail: "started" });
    useEngine.setState({ snapshot: snapshot({ login: login() }) });

    render(<LoginPanel />);
    await userEvent.click(manual());

    expect(requested).toHaveBeenCalledOnce();
  });

  it("drives the sidecar through the automated route, not the manual one", async () => {
    const forced = vi
      .spyOn(api, "requestAutomatedLogin")
      .mockResolvedValue({ requested: true, detail: "started" });
    const plain = vi.spyOn(api, "requestLogin");
    useEngine.setState({ snapshot: snapshot({ login: login(), switches: automationOn() }) });

    render(<LoginPanel />);
    await userEvent.click(automated());

    expect(forced).toHaveBeenCalledOnce();
    expect(
      plain,
      "the two buttons must not collapse onto one endpoint, or the drive is lost",
    ).not.toHaveBeenCalled();
  });

  it("will not force a login while live trading is on", () => {
    useEngine.setState({
      snapshot: snapshot({
        login: login(),
        switches: switches().map((entry) =>
          entry.key === "live_trading" ? toggle("live_trading", { value: true }) : entry,
        ),
      }),
    });

    render(<LoginPanel />);

    expect(
      automated(),
      "re-authenticating mid-session can invalidate the token the live session trades on",
    ).toBeDisabled();
    expect(manual()).toBeEnabled();
    expect(screen.getByText(/live trading is on/)).toBeInTheDocument();
  });

  it("will not force an automated login while its switch is off", () => {
    useEngine.setState({ snapshot: snapshot({ login: login() }) });

    render(<LoginPanel />);

    expect(
      automated(),
      "the engine refuses every automated path while the switch is off, the forced one too",
    ).toBeDisabled();
    expect(manual()).toBeEnabled();
    expect(screen.getByText(/automated login switch is off/)).toBeInTheDocument();
  });

  it("will not offer a forced login with no sidecar configured", () => {
    useEngine.setState({
      snapshot: snapshot({
        login: login({ browser_configured: false }),
        switches: automationOn(),
      }),
    });

    render(<LoginPanel />);

    expect(automated()).toBeDisabled();
    expect(manual()).toBeEnabled();
    expect(screen.getByText(/DHAN_BROWSER_URL is not set/)).toBeInTheDocument();
  });

  it("surfaces a refusal instead of pretending the login started", async () => {

    vi.spyOn(api, "requestLogin").mockRejectedValue(
      new Error('{"requested":false,"detail":"a Dhan login is already in progress"}'),
    );
    useEngine.setState({ snapshot: snapshot({ login: login() }) });

    render(<LoginPanel />);
    await userEvent.click(manual());

    expect(
      await screen.findByText(/already in progress/),
    ).toBeInTheDocument();
  });

  it("offers the cached start only when a cached token exists", () => {
    useEngine.setState({ snapshot: snapshot({ login: login() }) });
    const { unmount } = render(<LoginPanel />);
    expect(
      cachedButton(),
      "with nothing cached there is no token to start from",
    ).toBeDisabled();
    expect(screen.getByText(/no cached access token on disk/)).toBeInTheDocument();
    unmount();

    useEngine.setState({
      snapshot: snapshot({
        login: login({
          cached_session: {
            obtained_today: true,
            valid_for: "7h 41m",
            expires_at_ms: 1_700_000_000_000,
          },
        }),
      }),
    });
    render(<LoginPanel />);

    expect(cachedButton()).toBeEnabled();
    expect(screen.getByText(/7h 41m left · today/)).toBeInTheDocument();
  });

  it("starts from cache without touching either login route", async () => {
    const cachedCall = vi
      .spyOn(api, "requestCachedLogin")
      .mockResolvedValue({ requested: true, detail: "started" });
    const fresh = vi.spyOn(api, "requestLogin");
    const forced = vi.spyOn(api, "requestAutomatedLogin");
    useEngine.setState({
      snapshot: snapshot({
        login: login({
          cached_session: {
            obtained_today: true,
            valid_for: "7h 41m",
            expires_at_ms: 1_700_000_000_000,
          },
        }),
      }),
    });

    render(<LoginPanel />);
    await userEvent.click(cachedButton());

    expect(cachedCall).toHaveBeenCalledOnce();
    expect(
      fresh,
      "starting from cache must spend no consent, so neither login route may be called",
    ).not.toHaveBeenCalled();
    expect(forced).not.toHaveBeenCalled();
  });
});

describe("the Dhan login panel under the kill switch", () => {
  beforeEach(resetEngine);

  it("offers no login of either account while the kill switch is engaged", () => {
    useEngine.setState({
      snapshot: snapshot({
        login: login(),
        switches: switches().map((entry) =>
          entry.key === "kill_switch"
            ? toggle("kill_switch", { value: true })
            : entry.key === "broker_automated_login"
              ? toggle("broker_automated_login", { value: true })
              : entry,
        ),
      }),
    });

    render(<LoginPanel />);

    expect(manual()).toBeDisabled();
    expect(automated()).toBeDisabled();
    expect(manual()).toHaveAttribute("title", expect.stringContaining("kill switch"));
    expect(screen.getAllByText(/the kill switch is engaged/)).toHaveLength(1);
  });

  it("no longer sends the operator to the kill switch to log in", () => {
    useEngine.setState({
      snapshot: snapshot({
        login: login(),
        switches: switches().map((entry) =>
          entry.key === "live_trading" ? toggle("live_trading", { value: true }) : entry,
        ),
      }),
    });

    render(<LoginPanel />);

    expect(
      screen.getByText("live trading is on; turn Live Trading off first"),
    ).toBeInTheDocument();
    expect(screen.queryByText(/stop it with the kill switch/)).toBeNull();
  });
});
