import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { RuntimeFlow } from "../../../src/box_arbitrage/flowchart/RuntimeFlow";
import { NodeReport } from "../../../src/box_arbitrage/controls/NodeReport";
import { advanced, counts } from "../../../src/box_arbitrage/flowchart/runtimeLayout";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import { runtimeEdge, runtimeNode, runtimeView, snapshot } from "../../support/factories";
import type { RuntimeNode, RuntimeView } from "../../../src/types/api";

function publish(runtime: RuntimeView, link: "open" | "reconnecting" = "open") {
  act(() => {
    useEngine.setState({
      snapshot: snapshot({ runtime }),
      link,
      synchronised: link === "open",
      receivedAt: Date.now(),
      publishIntervalMs: 250,
    });
  });
}

const edgeState = (container: HTMLElement, from: string, to: string): string | null => {
  const found = container.querySelector(`.runtime-edge[data-from="${from}"][data-to="${to}"]`);
  return found?.getAttribute("data-state") ?? null;
};

const withCounts = (feed: number, broker: number | null, mode = "paper"): RuntimeView =>
  runtimeView({
    mode,
    edges: [runtimeEdge("feed", "selector", feed), runtimeEdge("executioner", "broker", broker)],
  });

describe("the runtime flow", () => {
  beforeEach(() => {
    resetEngine();
  });

  it("waits rather than drawing a graph the engine has not described", () => {
    render(<RuntimeFlow />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("states every node in words, not only in colour", () => {
    publish(runtimeView());
    render(<RuntimeFlow />);

    expect(screen.getByRole("button", { name: "Dhan orders · not built" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Main feed · active" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Watcher · active" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: / · / })).toHaveLength(12);
  });

  it("moves an edge only when its counter moves between frames", () => {
    publish(withCounts(10, null));
    const { container } = render(<RuntimeFlow />);
    expect(edgeState(container, "feed", "selector"), "the first frame is not motion").toBe("idle");

    publish(withCounts(10, null));
    expect(edgeState(container, "feed", "selector")).toBe("idle");

    publish(withCounts(11, null));
    expect(edgeState(container, "feed", "selector")).toBe("flowing");
  });

  it("never moves the broker path in paper, whatever its counter says", () => {
    const previous = counts(withCounts(1, 1).edges);
    expect(advanced(previous, withCounts(1, 2, "paper").edges, "paper")).toEqual([]);
    expect(advanced(previous, withCounts(1, 2, "live").edges, "live")).toEqual([
      "executioner>broker",
    ]);
  });

  it("freezes when the stream is lost, and says so", () => {
    publish(withCounts(10, null));
    const { container } = render(<RuntimeFlow />);

    publish(withCounts(12, null), "reconnecting");

    expect(screen.getByText("frozen")).toBeInTheDocument();
    expect(screen.getByText(/none of it is known to be current/)).toBeInTheDocument();
    expect(edgeState(container, "feed", "selector")).toBe("idle");
  });

  it("opens a node's reason and facts from the list", async () => {
    publish(
      runtimeView({
        nodes: [
          runtimeNode("watcher", {
            state: "blocked",
            reason: "entries closed at 15:20",
            facts: [["depth qualified", "3 of 42"]],
          }),
        ],
      }),
    );
    function Page() {
      const [selected, setSelected] = useState<RuntimeNode | null>(null);
      return (
        <>
          <RuntimeFlow selected={selected} onSelect={setSelected} />
          <NodeReport selected={selected} onSelect={setSelected} />
        </>
      );
    }
    const { container } = render(<Page />);

    await userEvent.click(screen.getByRole("button", { name: "Watcher · blocked" }));

    const card = container.querySelector('.node-card[data-selected="true"]') as HTMLElement;
    expect(card, "selecting a node in the flow selects its report card").not.toBeNull();
    const detail = within(card);
    expect(detail.getByText(/entries closed at 15:20/)).toBeInTheDocument();
    expect(detail.getByText("3 of 42")).toBeInTheDocument();
    expect(
      container.querySelector('.runtime-node[data-selected="true"]'),
      "and the node is marked in the flow",
    ).not.toBeNull();
  });
});

describe("the engine flow's pills", () => {
  it("never calls a fresh stream 'live', and names an idle engine", () => {
    publish(withCounts(1, null, "idle"));
    render(<RuntimeFlow />);
    expect(screen.queryByText("live"), "live means live trading, not a fresh stream").toBeNull();
    expect(screen.getByText(/^streaming/)).toBeInTheDocument();
    expect(screen.getByText("idle")).toBeInTheDocument();
  });
});

describe("applied routes", () => {
  beforeEach(() => resetEngine());

  it("cannot pulse a route the engine has disabled", () => {
    const route = runtimeEdge("watcher", "pre_trade", 4);
    publish(runtimeView({ edges: [{ ...route, enabled: false }] }));
    const { container } = render(<RuntimeFlow />);
    publish(runtimeView({ edges: [{ ...route, count: 5, enabled: false }] }));

    expect(edgeState(container, "watcher", "pre_trade")).toBe("disabled");
  });

  it("drops a pulse as soon as that route is disabled", () => {
    const route = runtimeEdge("watcher", "pre_trade", 10);
    publish(runtimeView({ edges: [route] }));
    const { container } = render(<RuntimeFlow />);
    publish(runtimeView({ edges: [{ ...route, count: 11 }] }));
    expect(edgeState(container, "watcher", "pre_trade")).toBe("flowing");

    publish(runtimeView({ edges: [{ ...route, count: 11, enabled: false }] }));
    expect(edgeState(container, "watcher", "pre_trade")).toBe("disabled");
  });

  it("does not carry a paper pulse into the live mode", () => {
    publish(withCounts(10, null));
    const { container } = render(<RuntimeFlow />);
    publish(withCounts(11, null));
    expect(edgeState(container, "feed", "selector")).toBe("flowing");
    publish(withCounts(11, null, "live"));
    expect(edgeState(container, "feed", "selector")).toBe("idle");
  });
});
