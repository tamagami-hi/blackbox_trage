import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { api } from "../../src/api/client";
import { KILLED_NO_TOKEN, TokenPanel, tokenState } from "../../src/dhan/TokenPanel";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { snapshot, telegramView, toggle, token } from "../support/factories";

function show(overrides: Parameters<typeof snapshot>[0] = {}) {
  act(() => {
    useEngine.setState({ snapshot: snapshot(overrides) });
  });
  render(<TokenPanel />);
}

describe("the Dhan token panel", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("asks the engine to fetch the token now", () => {
    const fetched = vi
      .spyOn(api, "fetchToken")
      .mockResolvedValue({ requested: true, detail: "" });
    show();
    fireEvent.click(screen.getByRole("button", { name: /Fetch the token now/ }));
    expect(fetched).toHaveBeenCalledTimes(1);
  });

  it("offers the cached token only when one is cached", () => {
    show();
    expect(screen.getByRole("button", { name: /Start from the cached token/ })).toBeDisabled();
  });

  it("asks for nothing while the kill switch is engaged, and says why", () => {
    show({ switches: [toggle("kill_switch", { value: true })] });
    expect(screen.getByRole("button", { name: /Fetch the token now/ })).toBeDisabled();
    expect(screen.getByText(KILLED_NO_TOKEN)).toBeInTheDocument();
  });

  it("changes nothing in spectator", () => {
    show({ telegram: telegramView({ console_master: false }) });
    expect(screen.getByRole("button", { name: /Fetch the token now/ })).toBeDisabled();
  });

  it("shows a stop as the reason the fetch will not run again by itself", () => {
    const stopped = "the broker login service refused the request";
    show({ token: token({ stopped, last_error: stopped }) });
    expect(screen.getAllByText(stopped)).toHaveLength(1);
    expect(tokenState(token({ stopped }))).toBe("stopped until you fetch");
    expect(tokenState(token({ waiting_for_fetch: "1h 12m" }))).toBe("waiting 1h 12m");
    expect(tokenState(token({ pending: true }))).toBe("fetching");
  });
});
