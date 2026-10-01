import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { RealTimeCard, realTimeRows } from "../../../src/box_arbitrage/controls/LiveCards";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { depthFeed, feed, marketData, realTime, snapshot } from "../../support/factories";

describe("is the 20-level feed real time (FEED-12, metric 1), on its own card", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("says it waits for the engine before any snapshot", () => {
    render(<RealTimeCard />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("says why before any figure exists", () => {
    expect(realTimeRows(realTime({}), 0)).toBe("no contract on the depth feed yet");
    expect(realTimeRows(realTime({}), 12)).toBe(
      "no contract has both its books live yet, so the feeds are not compared",
    );
  });

  it("gives the rates, the misses each way and the median lead as short rows", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({
            depth: depthFeed({
              real_time: realTime({
                compared: 12,
                depth_updates_last_second: 418,
                main_updates_last_second: 390,
                depth_touches: 1_204,
                main_touches: 1_190,
                missed_by_depth: 3,
                missed_by_main: 12,
                lead_us: { p50: -1_500, p90: 4_200, samples: 256 },
              }),
            }),
            market_data: marketData({ deep_books: 12 }),
          }),
        }),
      });
    });
    render(<RealTimeCard />);
    expect(screen.getByText("updates a second").nextSibling).toHaveTextContent(
      "418 on 20 levels · 390 main",
    );
    expect(screen.getByText("touches missed").nextSibling).toHaveTextContent(
      "3 by 20 levels · 12 by main",
    );
    expect(screen.getByText("median lead").nextSibling).toHaveTextContent("-1.5 ms");
  });
});
