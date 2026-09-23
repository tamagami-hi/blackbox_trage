import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../src/api/client";
import { Tariffs } from "../../src/panels/Tariffs";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { profilesView, snapshot, tariffsView } from "../support/factories";

function withTariffs() {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        profiles_view: profilesView({
          active_name: "default",
          active_revision: 4,
          tariffs: tariffsView(),
        }),
      }),
    });
  });
}

describe("the statutory charges panel", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("shows no rate card when no revision is active rather than the compiled defaults", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({ profiles_view: profilesView({ tariffs: null }) }),
      });
    });
    render(<Tariffs />);

    expect(
      screen.getByText("no profile revision is active, so no rate card is in force"),
    ).toBeInTheDocument();
  });

  it("renders each rate as the percentage its source document prints", () => {
    withTariffs();
    render(<Tariffs />);

    expect(screen.getByText("0.15%")).toBeInTheDocument();
    expect(screen.getByText("18%")).toBeInTheDocument();
    expect(screen.getByText("₹20.00")).toBeInTheDocument();
  });

  it("says plainly that the rates are unreconciled", () => {
    withTariffs();
    render(<Tariffs />);

    expect(
      screen.getByText(/not yet reconciled against a contract note/),
    ).toBeInTheDocument();
  });

  it("carries the version fingerprint so a journal record can be traced to these rates", () => {
    withTariffs();
    render(<Tariffs />);

    expect(screen.getByText("tariff-0000000000000000")).toBeInTheDocument();
  });

  it("refuses to save a rate that is not a percentage", async () => {
    withTariffs();
    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));

    const field = screen.getByLabelText("securities transaction tax percent");
    await userEvent.clear(field);
    await userEvent.type(field, "not a rate");

    expect(screen.getByRole("button", { name: "save a revision" })).toBeDisabled();
  });

  it("refuses a rate above one hundred percent", async () => {
    withTariffs();
    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));

    const field = screen.getByLabelText("securities transaction tax percent");
    await userEvent.clear(field);
    await userEvent.type(field, "150");

    expect(screen.getByRole("button", { name: "save a revision" })).toBeDisabled();
  });

  it("scales a typed percentage into micro-percent without losing the last digit", async () => {
    withTariffs();
    const read = vi.spyOn(api, "profile").mockResolvedValue({
      name: "default",
      profile: { watcher: { heartbeat_ms: 50 }, tariffs: { anything: 1 } } as never,
    });
    const saved = vi
      .spyOn(api, "saveProfile")
      .mockResolvedValue({ saved: true, revision: 5 });

    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));
    const field = screen.getByLabelText("securities transaction tax percent");
    await userEvent.clear(field);
    await userEvent.type(field, "0.03503");
    await userEvent.click(screen.getByRole("button", { name: "save a revision" }));

    await waitFor(() => expect(saved).toHaveBeenCalled());
    expect(read).toHaveBeenCalledWith("default");
    const body = saved.mock.calls[0]?.[1];
    expect(body?.tariffs?.sell_securities_transaction_tax).toBe(35_030);
  });

  it("keeps every profile group the console does not understand", async () => {
    withTariffs();
    vi.spyOn(api, "profile").mockResolvedValue({
      name: "default",
      profile: {
        watcher: { heartbeat_ms: 50 },
        some_future_group: { kept: true },
      } as never,
    });
    const saved = vi
      .spyOn(api, "saveProfile")
      .mockResolvedValue({ saved: true, revision: 6 });

    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));
    await userEvent.click(screen.getByRole("button", { name: "save a revision" }));

    await waitFor(() => expect(saved).toHaveBeenCalled());
    const body = saved.mock.calls[0]?.[1];
    expect(body?.some_future_group).toEqual({ kept: true });
    expect(body?.watcher).toEqual({ heartbeat_ms: 50 });
  });

  it("saves a revision without applying it, and offers the apply separately", async () => {
    withTariffs();
    vi.spyOn(api, "profile").mockResolvedValue({
      name: "default",
      profile: {} as never,
    });
    vi.spyOn(api, "saveProfile").mockResolvedValue({ saved: true, revision: 7 });
    const applied = vi
      .spyOn(api, "applyProfile")
      .mockResolvedValue({ applied: true, revision: 7 });

    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));
    await userEvent.click(screen.getByRole("button", { name: "save a revision" }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "apply revision 7" })).toBeInTheDocument(),
    );
    expect(applied).not.toHaveBeenCalled();
    expect(
      screen.getByText(/revision 7 is saved and not yet in force/),
    ).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "apply revision 7" }));
    await waitFor(() => expect(applied).toHaveBeenCalledWith("default", 7, 4));
  });

  it("surfaces a refused save rather than looking like it worked", async () => {
    withTariffs();
    vi.spyOn(api, "profile").mockResolvedValue({
      name: "default",
      profile: {} as never,
    });
    vi.spyOn(api, "saveProfile").mockRejectedValue(new Error("a conflict"));

    render(<Tariffs />);
    await userEvent.click(screen.getByRole("button", { name: "edit rates" }));
    await userEvent.click(screen.getByRole("button", { name: "save a revision" }));

    await waitFor(() =>
      expect(screen.getByText(/a conflict/)).toBeInTheDocument(),
    );
  });
});
