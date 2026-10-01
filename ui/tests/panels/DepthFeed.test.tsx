import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { DepthFeed } from "../../src/panels/DepthFeed";
import { resetEngine, useEngine } from "../../src/stores/engine";
import {
  depthConnection,
  depthFeed,
  feed,
  marketData,
  snapshot,
  socketBudget,
  spread,
} from "../support/factories";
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

const faults: [string, keyof ReturnType<typeof marketData>][] = [
  ["malformed", "deep_malformed"],
  ["length mismatches", "deep_length_mismatch"],
  ["unknown segments", "deep_unknown_segment"],
  ["out of price order", "deep_unordered"],
  ["for nothing watched", "deep_unrouted"],
  ["unsupported codes", "deep_unsupported"],
];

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

  it("gives six key figures in plain words", () => {
    show({ connections: openOne, wanted: 32, placed: 30, books_waiting: 32 }, 32);

    expect(screen.getByText("streaming")).toBeInTheDocument();
    expect(valueOf("sockets")).toBe("1 open of 4");
    expect(valueOf("contracts")).toBe("30 of 32 placed");
    expect(valueOf("books live")).toBe("0 of 32 · 32 waiting");
    expect(valueOf("updates a second")).toBe("none yet");
    expect(valueOf("oldest book")).toBe("—");
    expect(valueOf("first book")).toBe("—");
  });

  it("shows a socket given up after Dhan's 805 beside the open count", () => {
    show({ connections: openOne, ceiling: 3, shed: 1, last_shed_code: 805, wanted: 32 });
    expect(valueOf("sockets")).toBe("1 open of 3 · 1 given up (code 805)");
  });

  it("reads as given up when no depth connection is allowed any more", () => {
    show({ ceiling: 0, shed: 4, last_shed_code: 805, wanted: 32 });
    expect(screen.getByText("off for the session")).toBeInTheDocument();
  });

  it("gives the live figures once books stream", () => {
    show(
      {
        connections: openOne,
        frames: 900,
        books_live: 30,
        books_waiting: 2,
        updates_last_second: 412,
        contracts_updated_last_second: 27,
        oldest_book_age_ms: 2_400,
        latency: {
          ...depthFeed().latency,
          first_book: spread({ p50: 180_000, p99: 610_000, worst: 900_000, samples: 14 }),
        },
      },
      32,
    );

    expect(valueOf("books live")).toBe("30 of 32 · 2 waiting");
    expect(valueOf("updates a second")).toBe("412 on 27 contracts");
    expect(valueOf("oldest book")).toBe("2.40 s");
    expect(valueOf("first book")).toBe("180 ms · worst 900 ms");
  });

  it("keeps the detail behind a closed disclosure", () => {
    show({ connections: openOne, wanted: 32 });
    const more = screen.getByText("more").closest("details");
    expect(more).not.toBeNull();
    expect(more?.open).toBe(false);
  });
});

describe("the detail behind more", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("gives each socket on one short line", () => {
    const quiet = depthFeed().connections.map((connection, at) =>
      at === 0
        ? depthConnection({
            open: true,
            instruments: 12,
            connects: 1,
            frames: 40,
            frame_age_ms: 47_000,
            quiet: true,
            updates_last_second: 0,
          })
        : connection,
    );
    show({ connections: quiet, wanted: 12, placed: 12 }, 12);

    expect(screen.getByText("streaming, one quiet")).toBeInTheDocument();
    expect(valueOf("socket 1")).toBe("open, quiet · 12 contracts · 0/s · 47.0 s ago");
    expect(valueOf("socket 2")).toBe("closed");
  });

  it("gives each latency as p50 with its worst or p99", () => {
    show({
      latency: {
        first_book: spread({ p50: 180_000, p99: 610_000, worst: 900_000, samples: 14 }),
        connect: spread({ p50: 140_000, p99: 200_000, worst: 260_000, samples: 3 }),
        frame_gap: spread({ p50: 4_200, p99: 95_000, worst: 1_200_000, samples: 256 }),
        decode: spread({ p50: 6, p99: 21, worst: 40, samples: 256 }),
        apply: spread({ p50: 11, p99: 48, worst: 90, samples: 256 }),
      },
    });

    expect(valueOf("connect")).toBe("140 ms · worst 260 ms");
    expect(valueOf("frame gap")).toBe("4.20 ms · p99 95.0 ms");
    expect(valueOf("decode")).toBe("6 µs · p99 21 µs");
    expect(valueOf("apply")).toBe("11 µs · p99 48 µs");
  });

  it("names the demand that opens the next socket, and nothing once the ceiling is planned", () => {
    show({ connections: openOne, sockets: 2, ceiling: 4, next_socket_at: 96, wanted: 60 });
    expect(valueOf("next socket at")).toBe("96 contracts");
  });

  it("says nothing more can open once the mode's ceiling is planned", () => {
    show({ connections: openOne, sockets: 3, ceiling: 3, wanted: 140 });
    expect(valueOf("next socket at")).toBe("—");
  });

  it("counts the sides superseded while the frame loop was away", () => {
    show({ connections: openOne, wanted: 32 }, 0, { deep_superseded: 214 });
    expect(valueOf("superseded")).toBe("214");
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

    expect(valueOf("counted")).toBe("5 of 5");
    expect(valueOf("20-level depth 0")).toBe("open · held 40s");
    expect(valueOf("20-level depth 1")).toBe("closed · held 35s");
    expect(valueOf("20-level depth 2")).toBe("free");
    expect(valueOf("main feed")).toBe("open");
    expect(valueOf("order update")).toBe("connecting");
    expect(valueOf("waits")).toBe("2 reconnects waited for a slot");
    expect(valueOf("held rule")).toContain("dhan-ping-timeout-40s-documented-unverified");
  });

  it("names a depth socket giving way only when one has", () => {
    showBudget({ gave_way: 0, giving_way: [], unconfirmed_closes: 0 });
    expect(screen.queryByText("gave way")).toBeNull();
    expect(screen.queryByText("unconfirmed closes")).toBeNull();
  });

  it("says which depth socket is giving way for a reconnect", () => {
    showBudget({ gave_way: 3, giving_way: [2], unconfirmed_closes: 1 });
    expect(valueOf("gave way")).toBe("3 depth sockets closed for a reconnect · slot 2 now");
    expect(valueOf("unconfirmed closes")).toBe("1 counted as held");
  });
});

describe("the depth feed's problems, shown only when there are any", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("has no problems group with every counter at zero", () => {
    show({});
    expect(screen.queryByText("Problems")).toBeNull();
  });

  it.each(faults)("counts %s once Dhan sends one", (label, field) => {
    show({}, 0, { [field]: 3 });
    expect(valueOf(label)).toBe("3");
  });

  it("shows Dhan's last text message once there is one", () => {
    show({ last_text: "subscription limit reached" });
    expect(valueOf("Dhan said")).toBe("subscription limit reached");
  });
});
