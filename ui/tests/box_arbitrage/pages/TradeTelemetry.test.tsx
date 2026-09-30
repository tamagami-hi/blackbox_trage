import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../../src/api/client";
import { TradeTelemetry } from "../../../src/box_arbitrage/pages/TradeTelemetry";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import {
  collectorView,
  executionView,
  opportunitiesView,
  opportunityRow,
  snapshot,
  tradeCycle,
  tradeDay,
} from "../../support/factories";

const NOTHING = { gains: "0.00", losses: "0.00", net: "0.00" };

async function panel(title: string): Promise<HTMLElement> {
  const heading = await screen.findByRole("heading", { name: title });
  const section = heading.closest("section");
  if (section === null) {
    throw new Error(`${title} is not a panel`);
  }
  return section;
}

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

  it("puts a settled box in completed trades with its fees, held time and exit", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    render(<TradeTelemetry />);

    const completed = within(await panel("Completed trades"));
    expect(completed.getByText("1676.01")).toBeInTheDocument();
    expect(completed.getByText("164.61")).toBeInTheDocument();
    expect(completed.getByText("235.18")).toBeInTheDocument();
    expect(completed.getByText("60.0 s")).toBeInTheDocument();
    expect(completed.getByText("EDGE_CONVERGED")).toBeInTheDocument();
    expect(within(await panel("Open trades")).getByText("nothing is open")).toBeInTheDocument();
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

  it("keeps an open box out of the completed trades", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({
        cycles: [tradeCycle({ state: "open", realised_net: null, exit_reason: null, closed_at_ms: null })],
        realised: { paper: NOTHING, live: NOTHING },
      }),
    );
    render(<TradeTelemetry />);

    const open = within(await panel("Open trades"));
    expect(open.getByText("open", { selector: ".box-status" })).toBeInTheDocument();
    expect(within(await panel("Completed trades")).getByText("no box settled on this day")).toBeInTheDocument();
  });

  it("marks each box live or paper, so a paper box is never read as a broker position", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({
        cycles: [
          tradeCycle({ intent: "2026-09-25-000108", mode: "live", state: "unwound" }),
          tradeCycle({ intent: "2026-09-25-000109", mode: "paper", state: "open", realised_net: null, exit_reason: null, closed_at_ms: null }),
        ],
        realised: { paper: NOTHING, live: NOTHING },
      }),
    );
    render(<TradeTelemetry />);

    const open = within(await panel("Open trades"));
    expect(open.getByText("PAPER", { selector: ".mode-badge" })).toBeInTheDocument();
    expect(open.queryByText("LIVE", { selector: ".mode-badge" })).toBeNull();
  });

  it("counts the day and rates it from the engine's cycles", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({
        cycles: [
          tradeCycle({ intent: "a" }),
          tradeCycle({ intent: "b", state: "aborted", established_at_ms: null, closed_at_ms: null, realised_net: null }),
          tradeCycle({ intent: "c", state: "needs_intervention", closed_at_ms: null, realised_net: null }),
          tradeCycle({ intent: "d", state: "open", symbol: "BANKNIFTY", closed_at_ms: null, realised_net: null }),
        ],
      }),
    );
    render(<TradeTelemetry />);

    const panelled = within(await panel("Counts and rates"));
    const counts = within(panelled.getByLabelText("PAPER · simulated"));
    const fact = (label: string) => counts.getByText(label, { selector: "dt" }).nextSibling;
    const live = within(panelled.getByLabelText("LIVE · real money"));
    expect(live.getByText("entries sent", { selector: "dt" }).nextSibling).toHaveTextContent("0");
    expect(fact("entries sent")).toHaveTextContent("4");
    expect(fact("established")).toHaveTextContent("3");
    expect(fact("settled")).toHaveTextContent("1");
    expect(fact("failed to execute (flat)")).toHaveTextContent("1");
    expect(fact("partial exits")).toHaveTextContent("1");
    expect(fact("success rate (established ÷ sent)")).toHaveTextContent("75.0%");
    expect(fact("completion rate (settled ÷ established)")).toHaveTextContent("33.3%");

    const failed = within(await panel("Failed trades"));
    expect(failed.getByText("failed to execute")).toBeInTheDocument();
    expect(failed.getByText("partial exit")).toBeInTheDocument();
  });

  it("keeps an all-time ledger beside the day's and names a day it could not read", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(
      tradeDay({
        all_time: {
          ...tradeDay().all_time,
          unreadable: ["2026-09-20: sequence 3 follows 1 with a gap"],
        },
      }),
    );
    render(<TradeTelemetry />);

    const ledger = within(await panel("Profit and loss"));
    const liveAllTime = ledger.getAllByLabelText("LIVE · real money")[1] as HTMLElement;
    const paperAllTime = ledger.getAllByLabelText("PAPER · simulated")[1] as HTMLElement;
    expect(within(liveAllTime).getByText("850.00")).toBeInTheDocument();
    expect(within(paperAllTime).getAllByText("1676.01").length).toBeGreaterThan(0);
    expect(ledger.queryByText("2526.01"), "paper and live are never summed").toBeNull();
    expect(ledger.getByText("2 journal days since 2026-09-23")).toBeInTheDocument();
    expect(ledger.getByText(/not counted: 2026-09-20/)).toBeInTheDocument();
    expect(ledger.getByText("paper: there are no broker fills to compare against")).toBeInTheDocument();
    const yesterday = ledger.getByText("2026-09-23", { selector: "td" }).closest("tr") as HTMLElement;
    expect(within(yesterday).getByText("850.00")).toHaveClass("mode-cell--live");
    expect(within(yesterday).getByText("0.00")).toHaveClass("mode-cell--paper");
  });

  it("names today's boxes missed with quantity awareness and none for a past day", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          missed: {
            distinct: 3,
            recent: [
              {
                box_id: "NIFTY|2026-09-29|2450000000|2455000000|long",
                first_seen_ms: 1_790_000_000_000,
                touch_net: "210.00",
                depth_net: null,
              },
            ],
          },
        }),
      });
    });
    render(<TradeTelemetry />);

    const counts = within(await panel("Counts and rates"));
    expect(counts.getByText("distinct boxes today").nextSibling).toHaveTextContent("3");
    expect(counts.getByText("NIFTY|2026-09-29|2450000000|2455000000|long")).toBeInTheDocument();
    expect(counts.getByText("cannot fill")).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByLabelText("day"), "2026-09-23");
    expect(await screen.findByText(/a past day has none to show/)).toBeInTheDocument();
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
    await screen.findByText("EDGE_CONVERGED");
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

  it("reads a postback into its box, leg and contract, with the raw body a click away", async () => {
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
              status: "PART_TRADED",
              box_intent: "2026-09-24-000001",
              leg: "entry K1 CE",
              contract: "NIFTY 25100 CALL 2026-10-06",
              side: "BUY",
              quantity: "75",
              filled: "50",
              price: "351.05",
              average: null,
              error: null,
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
              box_intent: null,
              leg: null,
              contract: null,
              side: null,
              quantity: null,
              filled: null,
              price: null,
              average: null,
              error: null,
              body: "not json",
              readable: false,
            },
          ],
        },
      }),
    );
    render(<TradeTelemetry />);

    expect(await screen.findByText("2026-09-24-000001 · entry K1 CE")).toBeInTheDocument();
    expect(screen.getByText("NIFTY 25100 CALL 2026-10-06")).toBeInTheDocument();
    expect(screen.getByText("PART_TRADED")).toBeInTheDocument();
    expect(screen.getByText("50 of 75")).toBeInTheDocument();
    expect(screen.getByText("351.05")).toBeInTheDocument();
    expect(screen.getByText(/order 112111182198/)).toBeInTheDocument();
    expect(screen.getByText("unreadable, 9 bytes")).toBeInTheDocument();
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
  it("holds the boxes qualifying on the latest pass, above the open trades", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          opportunities: opportunitiesView({
            qualifying: 2,
            pass_at_ms: 1_790_000_060_000,
            rows: [
              opportunityRow({
                symbol: "NIFTY",
                expected_net: "412.50",
                qualified: 3,
                qualifying_since_ms: 1_790_000_000_000,
                status: "proposed",
              }),
              opportunityRow({
                symbol: "RELIANCE",
                best_box: "2800.00/2820.00",
                direction: "short",
                expected_net: "90.00",
                qualified: 1,
                qualifying_since_ms: 1_789_999_000_000,
                status: "underlying held",
              }),
            ],
          }),
        }),
      });
    });
    const { container } = render(<TradeTelemetry />);

    const found = within(await panel("Qualifying now"));
    expect(found.getByText(/2 qualifying on the latest pass/)).toBeInTheDocument();
    expect(found.getByText("412.50")).toHaveClass("pnl-pos");
    expect(found.getByText("NIFTY").closest("tr")).toHaveClass("box-row--eligible");
    expect(found.getByText("RELIANCE").closest("tr")).not.toHaveClass("box-row--eligible");
    expect(found.getByText("underlying held")).toBeInTheDocument();

    const headings = [...container.querySelectorAll(".panel h2")].map((node) => node.textContent);
    expect(headings.indexOf("Qualifying now")).toBeLessThan(headings.indexOf("Open trades"));

    await userEvent.selectOptions(screen.getByLabelText("day"), "2026-09-23");
    expect(await screen.findByText(/choose today to see them/)).toBeInTheDocument();
  });

  it("names why nothing qualifies instead of holding an earlier pass's rows", async () => {
    vi.spyOn(api, "trades").mockResolvedValue(tradeDay());
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          opportunities: opportunitiesView({
            empty_reason: "Margin Sense admitted nothing: 17098.62 of headroom",
          }),
        }),
      });
    });
    render(<TradeTelemetry />);

    const found = within(await panel("Qualifying now"));
    expect(found.getByText(/Margin Sense admitted nothing/)).toBeInTheDocument();
    expect(found.queryByRole("table")).toBeNull();
  });
});
