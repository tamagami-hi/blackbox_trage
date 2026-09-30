import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { DepthFeed } from "../../src/panels/DepthFeed";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { depthFeed, feed, marketData, snapshot, socketBudget } from "../support/factories";
import type { DepthFeedView, SocketBudgetView } from "../../src/types/api";

function valueOf(label: string): string {
  const row = screen.getByText(label).parentElement;
  if (row === null) {
    throw new Error(`${label} is not rendered inside a row`);
  }
  return row.textContent?.slice(label.length) ?? "";
}

function showBudget(sockets: Partial<SocketBudgetView>) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ feed: feed({ sockets: socketBudget(sockets) }) }),
    });
  });
  render(<DepthFeed />);
}

function show(
  depth: Partial<DepthFeedView>,
  books = 0,
  market: Parameters<typeof marketData>[0] = {},
) {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        feed: feed({
          depth: depthFeed(depth),
          market_data: marketData({ deep_books: books, ...market }),
        }),
      }),
    });
  });
  render(<DepthFeed />);
}

const openOne = depthFeed().connections.map((connection, at) =>
  at === 0 ? { ...connection, open: true, instruments: 32, connects: 1 } : connection,
);

describe("the 20-level depth panel", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than reporting a feed it has not heard from", () => {
    render(<DepthFeed />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("is idle with nothing to watch", () => {
    show({});
    expect(screen.getByText("idle")).toBeInTheDocument();
  });

  it("says how many connections are open against the allowance and what they carry", () => {
    show({ connections: openOne, wanted: 32, placed: 32 }, 32);

    expect(screen.getByText("streaming")).toBeInTheDocument();
    expect(valueOf("open")).toBe("1 of 4 this mode allows (4 at most)");
    expect(valueOf("contracts")).toBe("32 on the feed of 32 wanted");
    expect(valueOf("books held")).toBe("32");
  });

  it("shows a connection given up after Dhan's 805, so the main feed is kept", () => {
    show({ connections: openOne, ceiling: 3, shed: 1, last_shed_code: 805, wanted: 32 });

    expect(valueOf("given up")).toBe("1 after code 805");
    expect(valueOf("open")).toBe("1 of 3 this mode allows (4 at most)");
  });

  it("names the demand that opens the next socket, one box short of what the open ones carry", () => {
    show({ connections: openOne, sockets: 2, ceiling: 4, next_socket_at: 96, wanted: 60 });

    expect(valueOf("next socket at")).toBe(
      "96 contracts wanted, one box short of what 2 carry",
    );
  });

  it("says nothing more can open once the mode's ceiling is planned", () => {
    show({ connections: openOne, sockets: 3, ceiling: 3, wanted: 140 });

    expect(valueOf("next socket at")).toBe("none: every socket this mode allows is planned");
  });

  it("says nothing was superseded while the pool outlived the main feed", () => {
    show({ connections: openOne, wanted: 32 });

    expect(valueOf("superseded waiting")).toBe(
      "none: no packet was replaced before the book read it",
    );
  });

  it("counts the sides superseded while the frame loop was away", () => {
    show({ connections: openOne, wanted: 32 }, 0, { deep_superseded: 214 });

    expect(valueOf("superseded waiting")).toBe(
      "214 replaced by a newer side of the same book",
    );
  });

  it("reads as given up when no depth connection is allowed any more", () => {
    show({ ceiling: 0, shed: 4, last_shed_code: 805, wanted: 32 });

    expect(screen.getByText("off for the session")).toBeInTheDocument();
  });

  it("counts all five of Dhan's websockets and the time a held one has left", () => {
    showBudget({
      counted: 5,
      waits: 2,
      rows: [
        { socket: "main feed", standing: "open", held_ms_left: null, counts: 1 },
        { socket: "20-level depth 0", standing: "open", held_ms_left: 39_100, counts: 2 },
        { socket: "20-level depth 1", standing: "closed", held_ms_left: 34_200, counts: 1 },
        { socket: "20-level depth 2", standing: "closed", held_ms_left: null, counts: 0 },
        { socket: "order update", standing: "connecting", held_ms_left: null, counts: 1 },
      ],
    });

    expect(valueOf("counted")).toContain("5 of 5");
    expect(valueOf("counted")).toContain("dhan-ping-timeout-40s-documented-unverified");
    expect(valueOf("20-level depth 0")).toBe(
      "open, counts 2, a lost connection counted for another 40s",
    );
    expect(valueOf("20-level depth 1")).toBe(
      "closed, counts 1, a lost connection counted for another 35s",
    );
    expect(valueOf("20-level depth 2")).toBe("closed, slot free");
    expect(valueOf("main feed")).toBe("open, counts 1");
    expect(valueOf("order update")).toBe("connecting, counts 1");
    expect(valueOf("waits")).toContain("2 reconnect(s) waited");
  });

  it("says which depth socket is giving way for a reconnect, and why the feed is not waiting", () => {
    showBudget({ gave_way: 3, giving_way: [2], unconfirmed_closes: 0 });

    expect(valueOf("gave way")).toBe("3 depth socket(s) asked to close, slot 2 now");
    expect(valueOf("closes unconfirmed")).toBe(
      "none: every close confirmed inside its two seconds",
    );
  });

  it("says when a close did not confirm, since the next socket had to give way", () => {
    showBudget({ gave_way: 2, giving_way: [], unconfirmed_closes: 1 });

    expect(valueOf("gave way")).toBe("2 depth socket(s) asked to close");
    expect(valueOf("closes unconfirmed")).toBe(
      "1 counted as held instead, so the next socket gave way",
    );
  });
});

describe("the 20-level packets the frame loop took", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("is shown once the depth feed has delivered, and not before", () => {
    show({}, 0, { deep_packets: 0 });
    expect(screen.queryByText("taken by the frame loop")).toBeNull();
  });

  it("counts every packet taken, routed or not", () => {
    show({}, 0, { deep_packets: 1_234, deep_routed: 1_200, deep_unrouted: 34 });
    expect(valueOf("taken by the frame loop")).toBe("1,234");
  });
});
