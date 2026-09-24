import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../src/api/client";
import { TradeTelemetry } from "../../src/pages/TradeTelemetry";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { collectorView, executionView, snapshot, tradeCycle, tradeDay } from "../support/factories";

function journalAt(records: number) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ execution: executionView({ journal_records: records }) }),
    });
  });
}

describe("the trade telemetry page", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("lists each box with its state and what it realised", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    render(<TradeTelemetry />);

    expect(await screen.findByText("1676.01")).toBeInTheDocument();
    expect(screen.getByText("closed", { selector: ".pill" })).toBeInTheDocument();
    expect(screen.getByText("EDGE_CONVERGED")).toBeInTheDocument();
  });

  it("opens a box into its orders and timeline", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    render(<TradeTelemetry />);

    await userEvent.click(await screen.findByLabelText("details for 2026-09-24-000001"));

    expect(screen.getByText("2026-09-24-000001-e0")).toBeInTheDocument();
    expect(screen.getByText("settled on EDGE_CONVERGED")).toBeInTheDocument();
    expect(
      screen.getByText("paper: there is no broker fill to compare against"),
      "paper must not show a box-versus-broker delta it cannot have",
    ).toBeInTheDocument();
  });

  it("says a box has not realised anything rather than showing a zero", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({ cycles: [tradeCycle({ state: "open", realised_net: null, exit_reason: null })] }),
    );
    render(<TradeTelemetry />);

    expect(await screen.findByText("not realised")).toBeInTheDocument();
  });

  it("shows a journal's damage instead of an empty day", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({ cycles: [], damage: "the journal will not replay: sequence 3 follows 1 with a gap" }),
    );
    render(<TradeTelemetry />);

    expect(await screen.findByText(/sequence 3 follows 1 with a gap/)).toBeInTheDocument();
  });

  it("follows today's journal as it grows and leaves a past day alone", async () => {
    const trades = vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    journalAt(2);
    render(<TradeTelemetry />);
    await screen.findByText("1676.01");
    const initial = trades.mock.calls.length;

    journalAt(5);
    await vi.waitFor(() => expect(trades.mock.calls.length).toBe(initial + 1));

    await userEvent.selectOptions(screen.getByLabelText("day"), "2026-09-23");
    await vi.waitFor(() => expect(trades).toHaveBeenLastCalledWith("2026-09-23"));
    const past = trades.mock.calls.length;
    journalAt(9);
    await new Promise((settle) => setTimeout(settle, 50));
    expect(trades.mock.calls.length, "a past day does not change when today's journal does").toBe(past);
  });

  it("names the order a postback belongs to", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({
        postbacks: {
          total: 2,
          unreadable: 1,
          rows: [
            {
              received_at_ms: 1_790_000_000_500,
              source: "203.0.113.9",
              bytes: 64,
              order_id: "112111182198",
              correlation_id: "2026-09-24-000001-e0",
              status: "TRADED",
              body: "{}",
              readable: true,
            },
            {
              received_at_ms: 1_790_000_000_400,
              source: null,
              bytes: 9,
              order_id: null,
              correlation_id: null,
              status: null,
              body: "not json",
              readable: false,
            },
          ],
        },
      }),
    );
    render(<TradeTelemetry />);

    expect(await screen.findByText("112111182198")).toBeInTheDocument();
    expect(screen.getByText("TRADED")).toBeInTheDocument();
    expect(screen.getByText("unreadable")).toBeInTheDocument();
    expect(screen.getByText("2 received · 1 unreadable")).toBeInTheDocument();
  });

  it("says projected records wait during an outage rather than calling them lost", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          collector: collectorView({
            journal_records: 40,
            projected_records: 25,
            projection_error: "Postgres did not answer within five seconds",
          }),
        }),
      });
    });
    render(<TradeTelemetry />);

    expect(
      await screen.findByText("15 records wait: Postgres did not answer within five seconds"),
    ).toBeInTheDocument();
  });
});
