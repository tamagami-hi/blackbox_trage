import { beforeEach, describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ExitControls } from "../../../src/box_arbitrage/controls/ExitControls";
import { resetProfileStore, useProfile } from "../../../src/box_arbitrage/stores/profile";
import { starterProfile } from "../../../src/box_arbitrage/stores/starter";
import type { ExitSettings } from "../../../src/types/api";

type Tariffs = Parameters<typeof starterProfile>[0];

function withCover(cover: number | null) {
  const draft = starterProfile({ brokerage_per_order_paise: 2_000 } as Tariffs);
  useProfile.setState({
    draft: { ...draft, exits: { ...draft.exits, exit_depth_cover: cover } as ExitSettings },
  });
}

describe("the exit's depth cover (EXT-7)", () => {
  beforeEach(() => resetProfileStore());

  it("reads 0 while a profile carries no cover, which leaves it off", () => {
    withCover(null);
    render(<ExitControls />);
    expect(screen.getByLabelText("exit depth cover")).toHaveValue("0");
  });

  it("sets the operator's 2, and 0 clears it rather than saving a cover of nothing", async () => {
    withCover(null);
    render(<ExitControls />);
    const field = screen.getByLabelText("exit depth cover");

    await userEvent.clear(field);
    await userEvent.type(field, "2");
    await userEvent.tab();
    expect(useProfile.getState().draft?.exits?.exit_depth_cover).toBe(2);

    await userEvent.clear(field);
    await userEvent.type(field, "0");
    await userEvent.tab();
    expect(useProfile.getState().draft?.exits?.exit_depth_cover).toBeNull();
  });

  it("takes a cover past ten to test against the market, with no console ceiling", async () => {
    withCover(2);
    render(<ExitControls />);
    const field = screen.getByLabelText("exit depth cover");

    await userEvent.clear(field);
    await userEvent.type(field, "25");
    await userEvent.tab();

    expect(useProfile.getState().draft?.exits?.exit_depth_cover).toBe(25);
    expect(field).not.toHaveAttribute("aria-invalid", "true");
  });
});

describe("the exit's pre-quote (EXT-6)", () => {
  beforeEach(() => resetProfileStore());

  it("sets the operator's 70, and 0 clears it rather than saving a share of nothing", async () => {
    withCover(null);
    render(<ExitControls />);
    const field = screen.getByLabelText("pre-quote share");
    expect(field).toHaveValue("0");

    await userEvent.clear(field);
    await userEvent.type(field, "70");
    await userEvent.tab();
    expect(useProfile.getState().draft?.exits?.prequote_percent).toBe(70);

    await userEvent.clear(field);
    await userEvent.type(field, "0");
    await userEvent.tab();
    expect(useProfile.getState().draft?.exits?.prequote_percent).toBeNull();
  });
});

describe("the 20-level exit walk, among the exit settings", () => {
  beforeEach(() => resetProfileStore());

  it("loads off and turns on without 20-level confirmation, which gates entries only", async () => {
    withCover(null);
    useProfile.setState({ editing: true });
    render(<ExitControls />);
    const toggle = screen.getByLabelText("20-level exit walk off") as HTMLButtonElement;
    expect(toggle.disabled).toBe(false);

    await userEvent.click(toggle);

    const watcher = useProfile.getState().draft?.watcher as { twenty_level_exits?: boolean };
    expect(watcher.twenty_level_exits).toBe(true);
  });
});
