import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { api } from "../../src/api/client";
import { ExecutionBook } from "../../src/panels/controls/ExecutionBook";
import { resetEngine, useEngine } from "../../src/stores/engine";
import { executionView, snapshot } from "../support/factories";
import type { ExecutionView } from "../../src/types/api";

function publish(overrides: Partial<ExecutionView>) {
  act(() => {
    useEngine.setState({ snapshot: snapshot({ execution: executionView(overrides) }) });
  });
}

const box = (intent: string) => ({
  intent,
  state: "open",
  margin_held: "45000.00",
  filled_units: [75, 75, 75, 75],
  requested_units: 75,
});

describe("the execution book", () => {
  beforeEach(() => {
    resetEngine();
    vi.restoreAllMocks();
  });

  it("waits rather than inventing an empty book", () => {
    render(<ExecutionBook />);
    expect(screen.getByText("waiting for the engine")).toBeInTheDocument();
  });

  it("says a journal will not replay instead of showing it as flat", () => {
    publish({ recovered: false, recovery_failed: "sequence gap at record 12" });
    render(<ExecutionBook />);

    expect(screen.getByText(/will not replay: sequence gap at record 12/)).toBeInTheDocument();
    expect(screen.getByText("unreplayable")).toBeInTheDocument();
  });

  it("asks the engine to unwind the residual box that was clicked", async () => {
    const requestUnwind = vi
      .spyOn(api, "requestUnwind")
      .mockResolvedValue({ requested: true, intent: "b-7" });
    publish({
      awaiting_unwind: 2,
      residual: [
        { intent: "b-7", residual_units: [75, 0, 0, 0], requested: false },
        { intent: "b-9", residual_units: [0, 75, 0, 0], requested: true },
      ],
    });
    render(<ExecutionBook />);

    await act(async () => {
      screen.getByLabelText("unwind b-7").click();
    });

    expect(requestUnwind).toHaveBeenCalledWith("b-7");
    expect(
      screen.getByLabelText("unwind b-9"),
      "a box the engine already holds a request for cannot be asked twice",
    ).toBeDisabled();
    expect(screen.getByText("unwind requested")).toBeInTheDocument();
  });

  it("shows the engine's refusal verbatim", async () => {
    vi.spyOn(api, "requestUnwind").mockRejectedValue(
      new Error('{"requested":false,"detail":"the kill switch is engaged and the book is flat"}'),
    );
    publish({
      awaiting_unwind: 1,
      residual: [{ intent: "b-7", residual_units: [75, 0, 0, 0], requested: false }],
    });
    render(<ExecutionBook />);

    await act(async () => {
      screen.getByLabelText("unwind b-7").click();
    });

    expect(await screen.findByText(/the kill switch is engaged/)).toBeInTheDocument();
  });

  it("says when the published list is shorter than the count", () => {
    publish({ open_boxes: 11, open: Array.from({ length: 8 }, (_, at) => box(`b-${at}`)) });
    render(<ExecutionBook />);

    expect(screen.getByText("showing 8 of 11")).toBeInTheDocument();
  });

  it("lists unresolved exposure apart from the open book", () => {
    publish({ unresolved_boxes: 1, unresolved: [box("b-3")], open_boxes: 0 });
    render(<ExecutionBook />);

    expect(screen.getByText("Unresolved exposure")).toBeInTheDocument();
    expect(screen.queryByText("Open")).not.toBeInTheDocument();
  });
});
