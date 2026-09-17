import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Timeline } from "../../src/components/Timeline";
import { engineEvent } from "../support/factories";

describe("the event timeline", () => {
  it("states that nothing has happened rather than showing an empty box", () => {
    render(<Timeline events={[]} />);
    expect(screen.getByText("nothing has happened yet")).toBeInTheDocument();
  });

  it("shows the newest event first, because that is what an operator looks for", () => {
    render(
      <Timeline
        events={[
          engineEvent({ at_ms: 1_700_000_000_000, text: "oldest" }),
          engineEvent({ at_ms: 1_700_000_060_000, text: "newest" }),
        ]}
      />,
    );

    const items = screen.getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("newest");
    expect(items[1]).toHaveTextContent("oldest");
  });

  it("keeps every event the frame carried, so a coalesced window is not lost", () => {
    const events = Array.from({ length: 25 }, (_, index) =>
      engineEvent({ at_ms: 1_700_000_000_000 + index * 1000, text: `event ${index}` }),
    );

    render(<Timeline events={events} />);

    expect(screen.getAllByRole("listitem")).toHaveLength(25);
    expect(screen.getByText("event 0")).toBeInTheDocument();
    expect(screen.getByText("event 24")).toBeInTheDocument();
  });

  it("marks a problem so it reads differently from routine traffic", () => {
    render(
      <Timeline
        events={[engineEvent({ kind: "problem", text: "login failed: no credentials" })]}
      />,
    );

    expect(screen.getByRole("listitem")).toHaveAttribute("data-kind", "problem");
  });
});
