import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../../src/api/client";
import { TradeControls } from "../../../src/box_arbitrage/pages/TradeControls";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { resetProfileStore, useProfile } from "../../../src/box_arbitrage/stores/profile";
import {
  executionView,
  profilesView,
  snapshot,
  tariffsView,
  telegramView,
  watcherView,
} from "../../support/factories";
import type { SavedProfile } from "../../../src/types/api";

const PROFILE: SavedProfile = {
  selector: { band: "two", refresh_ms: 50, min_days_to_expiry: 1 },
  margin: {
    entered_budget_paise: 50_000_000,
    authoritative_source: "entered_budget",
    increase_with_realised_profit: false,
    decrease_with_realised_loss: false,
    refresh_seconds: 0,
    pad_percent: 120,
  },
  watcher: {
    heartbeat_ms: 50,
    entry_gate_paise: 120_000,
    safety_buffer_paise: 15_000,
    entry_slippage_paise: 25_000,
    exit_slippage_paise: 25_000,
    entry_gate_per_unit_paise: 0,
    safety_buffer_per_unit_paise: 0,
    entry_slippage_per_unit_paise: 0,
    exit_slippage_per_unit_paise: 0,
    long_boxes: true,
    short_boxes: true,
    duplication: "highest_expected_net",
    quantity_aware: true,
    depth_pad_percent: 10,
  },
  execution: {
    lot_multiplier: 1,
    carry_overnight: false,
    close_by_ist_minute: 15 * 60 + 15,
    entries_stop_ist_minute: null,
    confirmation_poll_percent: 80,
    rewind_percent: 10,
    order_stream_tail_ms: 30_000,
    retry_percent: 90,
    retry_attempts: 1,
    order_type: "limit",
    aggressive_limit_ticks: 0,
    validity: "day",
    product: "margin",
    trade_proof_seconds: null,
    trade_proof_ticks: null,
    stock_options_live: false,
  },
  exits: {
    convergence_floor_paise: 20_000,
    convergence_percent: 20,
    profit_capture_percent: 75,
    minimum_capture_percent: 75,
    minimum_exit_net_paise: 60_000,
    minimum_exit_net_per_unit_paise: 0,
    floor: "realisable_net",
    expiry_safety_minutes: 45,
    minimum_hold_ms: 2_000,
  },
  tariffs: {
    brokerage_per_order_paise: 2_000,
    sell_securities_transaction_tax: 150_000,
    exchange_transaction: 35_030,
    investor_protection_fund: 500,
    securities_board: 100,
    buy_stamp_duty: 3_000,
    goods_and_services_tax: 18_000_000,
  },
  some_future_group: { kept: true },
} as never;

function engineWithProfile() {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        profiles_view: profilesView({
          names: ["default", "cautious"],
          active_name: "default",
          last_used: "default",
          active_revision: 11,
          tariffs: tariffsView(),
        }),
      }),
    });
  });
}

async function openPage({ editing = true }: { editing?: boolean } = {}) {
  vi.spyOn(api, "profile").mockResolvedValue({ name: "default", profile: PROFILE });
  engineWithProfile();
  render(<TradeControls />);
  await waitFor(() =>
    expect(screen.getByLabelText("entry gate")).toBeInTheDocument(),
  );
  if (editing) {
    await userEvent.click(screen.getByLabelText("enable edits off"));
  }
}

describe("the trade controls page", () => {
  beforeEach(() => {
    resetEngine();
    resetProfileStore();
    vi.restoreAllMocks();
  });

  it("groups the settings by stage, in the order data flows", async () => {
    await openPage({ editing: false });
    const groups = [...document.querySelectorAll(".trade-controls h2")].map(
      (heading) => heading.textContent,
    );
    expect(groups).toEqual([
      "Universe and selector",
      "Margin and budget",
      "Watcher · 5 levels",
      "Entries and orders",
      "Exits",
      "The trading day",
      "Charges",
    ]);
    expect(
      screen.getByLabelText("order type LIMIT").closest("section")?.querySelector("h2")
        ?.textContent,
    ).toBe("Entries and orders");
    expect(
      screen.getByLabelText("convergence floor").closest("section")?.querySelector("h2")
        ?.textContent,
    ).toBe("Exits");
  });

  it("says there is nothing to edit rather than showing empty controls", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({ profiles_view: profilesView({ active_name: null }) }),
      });
    });
    render(<TradeControls />);

    expect(
      screen.getByText("no profile is saved yet; name one under new profile to start"),
    ).toBeInTheDocument();
    expect(screen.getByLabelText("enable edits off")).toBeDisabled();
    expect(
      screen.getByText("create a profile or pick one first"),
      "a greyed switch says why, so it cannot read as a market-hours lock",
    ).toBeInTheDocument();
  });

  it("creates a first profile from the engine's card and refuses to save its zeros", async () => {
    const rate = (key: string, label: string, micro_percent: number) => ({
      key,
      label,
      micro_percent,
      percent: String(micro_percent / 1_000_000),
      basis: "",
      source: "",
    });
    const card = tariffsView({
      rows: [
        rate("sell_securities_transaction_tax", "securities transaction tax", 150_000),
        rate("exchange_transaction", "exchange transaction", 35_030),
        rate("investor_protection_fund", "investor protection fund", 500),
        rate("securities_board", "SEBI fee", 100),
        rate("buy_stamp_duty", "stamp duty", 3_000),
        rate("goods_and_services_tax", "GST", 18_000_000),
      ],
    });
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({ active_name: null, published_card: card }),
        }),
      });
    });
    render(<TradeControls />);

    await userEvent.type(screen.getByLabelText("new profile"), "first");
    await userEvent.click(screen.getByRole("button", { name: "create" }));

    expect(screen.getByLabelText("entry gate")).toBeEnabled();
    expect(screen.getByLabelText("securities transaction tax percent")).toHaveValue("0.15");
    expect(screen.getByRole("button", { name: "save and apply" })).toBeDisabled();
    expect(
      screen.getByText("Set entry gate, margin budget, profit capture, selector refresh, unconfirmed-leg thresholds, failed-leg retry, order stream tail before saving."),
    ).toBeInTheDocument();
  });

  it("opens the most recently saved profile when none is in force", async () => {
    const profile = vi
      .spyOn(api, "profile")
      .mockResolvedValue({ name: "cautious", profile: PROFILE });
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({
            names: ["cautious", "default"],
            active_name: null,
            last_used: "cautious",
            tariffs: tariffsView(),
          }),
        }),
      });
    });
    render(<TradeControls />);

    await waitFor(() => expect(profile).toHaveBeenCalledWith("cautious"));
    await waitFor(() =>
      expect(screen.getByLabelText("profile")).toHaveValue("cautious"),
    );
  });

  it("in spectator no profile can be created, edited, saved or reset", async () => {
    const save = vi.spyOn(api, "saveProfile");
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({ active_name: null, published_card: tariffsView() }),
          telegram: telegramView({ console_master: false }),
        }),
      });
    });
    render(<TradeControls />);

    expect(screen.getByLabelText("new profile")).toBeDisabled();
    expect(screen.getByRole("button", { name: "create" })).toBeDisabled();
    expect(save).not.toHaveBeenCalled();
  });

  it("in spectator a loaded profile is shown but cannot be edited or saved", async () => {
    await openPage({ editing: false });
    act(() => {
      useEngine.setState((store) => ({
        snapshot:
          store.snapshot === null
            ? null
            : { ...store.snapshot, telegram: telegramView({ console_master: false }) },
      }));
    });

    expect(screen.getByLabelText("entry gate")).toBeDisabled();
    expect(screen.getByLabelText("enable edits off")).toBeDisabled();
    expect(screen.getByRole("button", { name: "save and apply" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "reset to saved" })).toBeDisabled();
  });

  it("locks every control until edits are enabled, and enabling them pauses nothing", async () => {
    const setSwitch = vi.spyOn(api, "setSwitch");
    await openPage({ editing: false });

    expect(screen.getByLabelText("entry gate")).toBeDisabled();
    expect(screen.getByLabelText("box around ATM ±3")).toBeDisabled();

    await userEvent.click(screen.getByLabelText("enable edits off"));

    expect(screen.getByLabelText("entry gate")).toBeEnabled();
    expect(setSwitch, "editing must not touch a run switch").not.toHaveBeenCalled();
  });

  it("loads the active profile and shows money in rupees", async () => {
    await openPage();

    expect(screen.getByLabelText("entry gate")).toHaveValue("1200.00");
    expect(screen.getByLabelText("entered trade budget")).toHaveValue("500000.00");
  });

  it("shows the minimum hold and what it deferred, so a sub-second round trip is visible", async () => {
    await openPage();
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({
            names: ["default", "cautious"],
            active_name: "default",
            last_used: "default",
            active_revision: 11,
            tariffs: tariffsView(),
          }),
          watcher: watcherView({
            configured: true,
            exits_waiting_hold: 1,
            exits_deferred_by_hold: 3,
            exits_awaiting_prequote: 2,
          }),
          execution: executionView({ fastest_round_trip_ms: 2_140 }),
        }),
      });
    });

    expect(screen.getByLabelText("minimum hold")).toHaveValue("2000");
    const exits = screen.getByRole("region", { name: "Exits" });
    expect(within(exits).getByText("waiting out the hold").nextSibling).toHaveTextContent("1");
    expect(within(exits).getByText("deferred by the hold").nextSibling).toHaveTextContent("3");
    expect(within(exits).getByText("waiting for the pre-quote").nextSibling).toHaveTextContent(
      "2",
    );
    expect(within(exits).getByText("fastest round trip").nextSibling).toHaveTextContent("2.14 s");
  });

  it("shows how far exact margins sat from Margin Sense's estimates (MRG-10)", async () => {
    await openPage();
    act(() => {
      useEngine.setState({
        snapshot: snapshot({ watcher: watcherView({ configured: true }) }),
      });
    });
    expect(screen.getByLabelText("margin gap metric")).toHaveTextContent(
      "exact margin against Margin Sense: no entry measured yet",
    );
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({
            names: ["default", "cautious"],
            active_name: "default",
            last_used: "default",
            active_revision: 11,
            tariffs: tariffsView(),
          }),
          watcher: watcherView({ configured: true }),
          execution: executionView({
            margin_gap: { p50: "+20.00%", p90: "+88.00%", samples: 9 },
          }),
        }),
      });
    });
    expect(screen.getByLabelText("margin gap metric")).toHaveTextContent(
      "exact margin against Margin Sense: median +20.00% · 90th +88.00% · 9 entries",
    );
  });

  it("shows the depth pad and how many strikes it thinned out", async () => {
    await openPage();
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({
            names: ["default", "cautious"],
            active_name: "default",
            last_used: "default",
            active_revision: 11,
            tariffs: tariffsView(),
          }),
          watcher: watcherView({ configured: true, depth_thinned: 7, depth_pad_percent: 10 }),
        }),
      });
    });

    expect(screen.getByLabelText("depth pad")).toHaveValue("10");
    expect(screen.getByLabelText("depth pad metric")).toHaveTextContent(
      "strikes the 10% pad left too thin for the size in the latest pass: 7",
    );
    const settings = document.querySelector(".trade-controls") as HTMLElement;
    for (const live of ["depth pad metric", "margin gap metric", "selector pace"]) {
      expect(
        within(settings).queryByLabelText(live),
        `${live} is a live figure, so it lives in live evaluation, not among the settings`,
      ).toBeNull();
    }
  });

  it("shows the close-by time as a clock and the lead it leaves", async () => {
    await openPage();

    expect(screen.getByLabelText("close by")).toHaveValue("15:15");
    expect(screen.getByText(/15 minutes before the close/)).toBeInTheDocument();
  });

  it("refuses a market entry and says why, rather than hiding the option", async () => {
    await openPage();

    const market = screen.getByLabelText("order type MARKET");
    expect(market).toBeDisabled();
    expect(market).toHaveAttribute(
      "title",
      expect.stringContaining("surrenders the only thing the strategy earns"),
    );
  });

  it("asks for an allowance only once an aggressive limit is chosen", async () => {
    await openPage();

    expect(screen.queryByLabelText("aggressive allowance")).not.toBeInTheDocument();
    expect(
      screen.queryByLabelText("buy to sell gap, little effect since hedge-first"),
    ).not.toBeInTheDocument();

    await act(async () => {
      screen.getByLabelText("order type AGGRESSIVE LIMIT").click();
    });
    expect(screen.getByLabelText("aggressive allowance")).toBeInTheDocument();
  });

  it("offers multiple boxes per underlying now that it is built", async () => {
    await openPage();

    const multiple = screen.getByLabelText("duplication multiple per underlying");
    expect(multiple).toBeEnabled();
    await act(async () => {
      multiple.click();
    });
    expect(screen.getByLabelText("duplication multiple per underlying")).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("offers the account margin in paper too, and then the realised switches step aside", async () => {
    await openPage();
    const account = screen.getByLabelText("authoritative source account margin");
    expect(account).toBeEnabled();

    await userEvent.click(account);

    expect(screen.getByLabelText(/^increase with realised profit (on|off)$/)).toBeDisabled();
    expect(screen.getByLabelText(/^decrease with realised loss (on|off)$/)).toBeDisabled();
  });

  it("closes every box or carries overnight at close-by, one at a time", async () => {
    await openPage();

    expect(screen.getByLabelText("at close-by close every box")).toBeChecked();
    const carry = screen.getByLabelText("at close-by carry overnight");
    expect(carry).toBeEnabled();
    await userEvent.click(carry);

    expect(screen.getByText("unsaved")).toBeInTheDocument();
    expect(screen.getByLabelText("at close-by carry overnight")).toBeChecked();
    expect(screen.getByLabelText("at close-by close every box")).not.toBeChecked();
  });

  it("governs unconfirmed legs by two P&L thresholds and no timer", async () => {
    await openPage();

    expect(screen.getByLabelText("confirmation poll")).toHaveValue("80");
    expect(screen.getByLabelText("rewind")).toHaveValue("10");
    expect(screen.queryByLabelText("postback wait")).toBeNull();
    expect(screen.queryByLabelText(/immediate partial unwind/)).toBeNull();
  });

  it("starts clean, and an edit marks it unsaved", async () => {
    await openPage();
    expect(screen.getByText("clean")).toBeInTheDocument();

    await userEvent.click(screen.getByLabelText("box around ATM ±3"));

    expect(screen.getByText("unsaved")).toBeInTheDocument();
  });

  it("blocks a profile switch while edits are unsaved rather than losing them", async () => {
    await openPage();
    await userEvent.click(screen.getByLabelText("box around ATM ±3"));

    expect(screen.getByLabelText("profile")).toBeDisabled();
  });

  it("saves and applies in one step, then locks the controls again", async () => {
    await openPage();
    const saved = vi
      .spyOn(api, "saveProfile")
      .mockResolvedValue({ saved: true, revision: 12 });
    const applied = vi
      .spyOn(api, "applyProfile")
      .mockResolvedValue({ applied: true, revision: 12 });

    await userEvent.click(screen.getByLabelText("box around ATM ±3"));
    await userEvent.click(screen.getByRole("button", { name: "save and apply" }));

    await waitFor(() => expect(applied).toHaveBeenCalledWith("default", 12, 11));
    const body = saved.mock.calls[0]?.[1];
    expect((body?.selector as { band: string }).band).toBe("three");
    expect(body?.some_future_group).toEqual({ kept: true });
    await waitFor(() => expect(screen.getByLabelText("enable edits off")).toBeInTheDocument());
    expect(screen.getByLabelText("entry gate")).toBeDisabled();
  });

  it("resets a dirty draft back to the saved revision", async () => {
    await openPage();
    await userEvent.click(screen.getByLabelText("box around ATM ±3"));
    expect(screen.getByText("unsaved")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "reset to saved" }));

    expect(screen.getByText("clean")).toBeInTheDocument();
    expect(screen.getByLabelText("box around ATM ±2")).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("a market snapshot never overwrites what is being typed", async () => {
    await openPage();
    await userEvent.click(screen.getByLabelText("box around ATM ±1"));

    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          profiles_view: profilesView({
            names: ["default"],
            active_name: "default",
            last_used: "default",
            active_revision: 11,
            tariffs: tariffsView(),
          }),
        }),
      });
    });

    expect(screen.getByLabelText("box around ATM ±1")).toHaveAttribute(
      "aria-checked",
      "true",
    );
    expect(screen.getByText("unsaved")).toBeInTheDocument();
  });

  it("edits a statutory rate as the percentage its source prints", async () => {
    await openPage();
    const field = screen.getByLabelText("securities transaction tax percent");
    expect(field).toHaveValue("0.15");

    await userEvent.clear(field);
    await userEvent.type(field, "0.2");

    const draft = useProfile.getState().draft as {
      tariffs: { sell_securities_transaction_tax: number };
    };
    expect(draft.tariffs.sell_securities_transaction_tax).toBe(200_000);
  });

  it("sets the trade proof in seconds and ticks, and 0 turns either off", async () => {
    await openPage();
    const window = screen.getByLabelText("trade proof window");
    expect(window).toHaveValue("0");

    await userEvent.clear(window);
    await userEvent.type(window, "60");
    const distance = screen.getByLabelText("trade proof distance");
    await userEvent.clear(distance);
    await userEvent.type(distance, "4");
    const draft = () =>
      useProfile.getState().draft as {
        execution: { trade_proof_seconds: number | null; trade_proof_ticks: number | null };
      };
    expect(draft().execution.trade_proof_seconds).toBe(60);
    expect(draft().execution.trade_proof_ticks).toBe(4);

    await userEvent.clear(window);
    await userEvent.type(window, "0");
    expect(
      draft().execution.trade_proof_seconds,
      "0 saves as unset, which the engine reads as off",
    ).toBeNull();
    expect(screen.getByLabelText("stock options in live off")).toBeInTheDocument();
  });

  it("surfaces a refused save instead of looking like it worked", async () => {
    await openPage();
    vi.spyOn(api, "saveProfile").mockRejectedValue(new Error("a validation refusal"));

    await userEvent.click(screen.getByLabelText("box around ATM ±3"));
    await userEvent.click(screen.getByRole("button", { name: "save and apply" }));

    await waitFor(() =>
      expect(screen.getByText(/a validation refusal/)).toBeInTheDocument(),
    );
    expect(screen.getByLabelText("enable edits on"), "a failed save keeps edits open").toBeInTheDocument();
  });
});
