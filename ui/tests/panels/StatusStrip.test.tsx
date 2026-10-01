import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { StatusStrip, pnlNow } from "../../src/panels/StatusStrip";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { feed, snapshot, socketBudget, switches, watcherView } from "../support/factories";

describe("the status strip", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than describing an engine it has not heard from", () => {
    render(<StatusStrip />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("says live trading is off, and names the kill switch only when it is engaged", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot() });
    });
    render(<StatusStrip />);
    expect(screen.getByText("off")).toBeInTheDocument();
    expect(screen.queryByText("kill switch engaged")).toBeNull();
  });

  it("names an engaged kill switch whatever live trading says", () => {
    const killed = switches().map((entry) =>
      entry.key === "kill_switch" ? { ...entry, value: true } : entry,
    );
    act(() => {
      useEngine.setState({ snapshot: snapshot({ switches: killed }) });
    });
    render(<StatusStrip />);
    expect(screen.getByText("kill switch engaged")).toBeInTheDocument();
    expect(screen.getByText("off")).toBeInTheDocument();
  });

  it("says live trading is on when it is", () => {
    const live = switches().map((entry) =>
      entry.key === "live_trading" ? { ...entry, value: true } : entry,
    );
    act(() => {
      useEngine.setState({ snapshot: snapshot({ switches: live }) });
    });
    render(<StatusStrip />);
    expect(screen.getByText("on")).toBeInTheDocument();
  });

  it("draws one slot per websocket, each named with its standing", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          feed: feed({
            sockets: socketBudget({
              counted: 2,
              rows: [
                { socket: "main feed", standing: "open", held_ms_left: null, counts: 1 },
                { socket: "20-level depth 0", standing: "closed", held_ms_left: 12_000, counts: 1 },
              ],
            }),
          }),
        }),
      });
    });
    render(<StatusStrip />);
    expect(screen.getByLabelText("main feed: open")).toBeInTheDocument();
    expect(screen.getByLabelText("20-level depth 0: closed, held 12s")).toBeInTheDocument();
  });

  it("gives the budget's growth and what is held, as the engine states them", () => {
    act(() => {
      useEngine.setState({
        snapshot: snapshot({
          watcher: watcherView({
            base_budget: "200000.00",
            effective_budget: "299950.01",
            committed_margin: "45000.00",
          }),
        }),
      });
    });
    const { container } = render(<StatusStrip />);
    expect(container.textContent).toContain("budget 200000.00 → 299950.01 · held 45000.00");
  });

  it("leaves strategy settings such as the entry stop to Trade Controls", () => {
    act(() => {
      useEngine.setState({ snapshot: snapshot() });
    });
    const { container } = render(<StatusStrip />);
    expect(container.textContent).not.toContain("entries stop");
    expect(container.textContent).not.toContain("close-by");
  });

  it("adds the unrealised mark to the day's realised net", () => {
    expect(pnlNow("120.50", "-20.25")).toBe("100.25");
    expect(pnlNow("120.50", "0.00")).toBe("120.50");
    expect(pnlNow("120.50", null), "an open box with no live book is not priced").toBe("not priced");
    expect(pnlNow(null, "5.00")).toBe("not priced");
  });
});
