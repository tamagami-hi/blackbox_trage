import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { RuntimeFlow } from "../../src/flowchart/RuntimeFlow";
import { advanced, counts } from "../../src/flowchart/runtimeLayout";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { runtimeEdge, runtimeNode, runtimeView, snapshot } from "../support/factories";
import type { RuntimeView } from "../../src/types/api";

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
  const edges = [...container.querySelectorAll(".runtime-edge")];
  const found = edges.find((edge) => edge.textContent === `${from} to ${to}`);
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

    expect(screen.getByRole("button", { name: "Dhan Broker · not built" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Feed · active" })).toBeInTheDocument();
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
    const { container } = render(<RuntimeFlow />);

    await userEvent.click(screen.getByRole("button", { name: "Watcher · blocked" }));

    const detail = within(container.querySelector(".runtime-detail") as HTMLElement);
    expect(detail.getByText(/entries closed at 15:20/)).toBeInTheDocument();
    expect(detail.getByText("3 of 42")).toBeInTheDocument();
  });
});

describe("the engine flow's pills", () => {
  it("never calls a fresh stream 'live', and names an idle engine", () => {
    publish(withCounts(1, null, "idle"));
    render(<RuntimeFlow />);
    expect(screen.queryByText("live"), "live means live trading, not a fresh stream").toBeNull();
    expect(screen.getByText("streaming")).toBeInTheDocument();
    expect(screen.getByText("idle")).toBeInTheDocument();
  });
});
