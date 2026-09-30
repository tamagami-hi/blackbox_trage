import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { SubscriptionTelemetry } from "../../src/panels/SubscriptionTelemetry";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { catalog, feed, marketData, snapshot } from "../support/factories";

function valueOf(label: string): string {
  const row = screen.getByText(label).parentElement;
  if (row === null) {
    throw new Error(`${label} is not rendered inside a row`);
  }
  return row.textContent?.slice(label.length) ?? "";
}

describe("the subscription universe panel", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("separates what was requested from what is actually quoting", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog({ spot_instruments: 218, band_subscribed: 4730 }),
          feed: feed({
            market_data: marketData({
              spot_quotes: { age_ms: 900, missing: 3, tracked: 218 },
              contracts_live: 3900,
              depth_live: 3880,
            }),
          }),
        }),
      });
    });
    render(<SubscriptionTelemetry />);

    expect(valueOf("requested")).toBe("4,945 sent in 51 messages");
    expect(
      valueOf("spots priced by REST"),
      "spots never ride the main feed, so their count comes from the REST store",
    ).toBe("215 of 218");
    expect(
      valueOf("legs quoting"),
      "subscribing 4,730 legs is not the same as 4,730 legs quoting",
    ).toBe("3,900 of 4,730");
    expect(valueOf("legs with a book")).toBe("3,880 of 4,730");
  });

  it("reads nothing as quoting before a packet arrives", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog({ band_subscribed: 4730 }),
          feed: feed({
            market_data: marketData({
              contracts_live: 0,
              depth_live: 0,
              packets: 0,
            }),
          }),
        }),
      });
    });
    render(<SubscriptionTelemetry />);

    expect(
      screen.getAllByText("0 of 4,730"),
      "a subscribed but silent universe must read as zero coverage, not as ready",
    ).toHaveLength(2);
  });

  it("says nothing was sent before the socket carried a request", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({ subscribed: 0, market_data: marketData({ messages_sent: 0 }) }),
        }),
      });
    });
    render(<SubscriptionTelemetry />);

    expect(screen.getByText("nothing sent yet")).toBeInTheDocument();
  });

  it("names the day's band, so a day narrowed to four strikes a side reads as ±4", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog({
            strikes_per_side: 4,
            band_ladders: 228,
            band_legs: 5016,
            band_subscribed: 4104,
            planned_total: 4104,
          }),
        }),
      });
    });
    render(<SubscriptionTelemetry />);

    expect(valueOf("ATM ±4 band")).toBe("4,104 legs · 228 ladders");
    expect(screen.queryByText("ATM ±5 band")).toBeNull();
  });

  it("marks refused packets as a fault rather than a tally", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({
            market_data: marketData({ unrouted: 4, malformed: 1, unsupported: 12 }),
          }),
        }),
      });
    });
    render(<SubscriptionTelemetry />);

    const refused = screen.getByText("4 unrouted, 1 malformed, 12 unsupported");
    expect(refused.className).toBe("error");
  });
});

describe("the feed's decode faults", () => {
  beforeEach(() => {
    resetEngine();
  });

  function show(depth_unordered: number, negative_quantity: number) {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          catalog: catalog(),
          feed: feed({ market_data: marketData({ depth_unordered, negative_quantity }) }),
        }),
      });
    });
    return render(<SubscriptionTelemetry />);
  }

  it("says nothing of a fault that has not happened", () => {
    show(0, 0);
    expect(screen.queryByText("books out of price order, dropped")).toBeNull();
    expect(screen.queryByText("negative quantities read as none")).toBeNull();
  });

  it("names each fault once it has happened", () => {
    show(3, 7);
    expect(valueOf("books out of price order, dropped")).toBe("3");
    expect(valueOf("negative quantities read as none")).toBe("7");
  });
});
