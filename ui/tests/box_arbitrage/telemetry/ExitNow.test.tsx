import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { api } from "../../../src/api/client";
import { OpenTrades } from "../../../src/box_arbitrage/telemetry/Cycles";
import { exitRefusal } from "../../../src/box_arbitrage/telemetry/ExitNow";
import { resetEngine, useEngine } from "../../../src/stores/engine";
import {
  boxMark,
  executionView,
  marksView,
  snapshot,
  switches,
  telegramView,
  toggle,
  tradeCycle,
  watcherView,
} from "../../support/factories";

const INTENT = "2026-09-28-000001";

const open = tradeCycle({
  intent: INTENT,
  state: "open",
  realised_net: null,
  exit_reason: null,
  closed_at_ms: null,
});

function engine(
  overrides: {
    killed?: boolean;
    master?: boolean;
    runState?: "running" | "draining" | "stopped";
    requested?: string[];
    marked?: boolean;
  } = {},
) {
  const {
    killed = false,
    master = true,
    runState = "running",
    requested = [],
    marked = true,
  } = overrides;
  act(() => {
    useEngine.setState({
      snapshot: snapshot({
        telegram: telegramView({ console_master: master }),
        switches: switches().map((row) =>
          row.key === "kill_switch" ? toggle("kill_switch", { value: killed }) : row,
        ),
        watcher: watcherView({
          run_state: runState,
          marks: marked
            ? marksView({ priced: 1, rows: [boxMark({ intent: INTENT })] })
            : marksView(),
        }),
        execution: executionView({ exit_requested: requested }),
      }),
      feedAgeMs: 100,
      feedSilenceLimitMs: 40_000,
    });
  });
}

beforeEach(() => {
  resetEngine();
});

afterEach(() => {
  vi.restoreAllMocks();
  resetEngine();
});

describe("the reason an exit by hand is refused", () => {
  const allowed = {
    spectator: false,
    killed: false,
    stopped: false,
    open: true,
    requested: false,
  };

  it("allows an open box on a master console with a running engine", () => {
    expect(exitRefusal(allowed)).toBeNull();
  });

  it("names the standing request ahead of every other reason", () => {
    expect(exitRefusal({ ...allowed, requested: true, spectator: true })).toBe("exit requested");
  });

  it("names spectator, the kill switch, a stopped engine and a box that is not open", () => {
    expect(exitRefusal({ ...allowed, spectator: true })).toBe(
      "spectator: the console changes nothing",
    );
    expect(exitRefusal({ ...allowed, killed: true })).toBe("the kill switch is engaged");
    expect(exitRefusal({ ...allowed, stopped: true })).toBe("execution is stopped");
    expect(exitRefusal({ ...allowed, open: false })).toBe(
      "only an open box can be closed by hand",
    );
  });
});

describe("the exit now control", () => {
  it("asks twice before it sends, and sends once", async () => {
    const exit = vi.spyOn(api, "exit").mockResolvedValue({ requested: true, intent: INTENT });
    engine();
    render(<OpenTrades cycles={[open]} />);

    await userEvent.click(screen.getByLabelText(`exit ${INTENT}`));
    expect(exit, "the first press arms, it does not send").not.toHaveBeenCalled();
    expect(screen.getByText(/it goes whatever the P&L/)).toBeInTheDocument();

    await userEvent.click(screen.getByLabelText(`confirm exit for ${INTENT}`));
    expect(exit).toHaveBeenCalledTimes(1);
    expect(exit).toHaveBeenCalledWith(INTENT);
  });

  it("can be called off before it sends", async () => {
    const exit = vi.spyOn(api, "exit").mockResolvedValue({ requested: true, intent: INTENT });
    engine();
    render(<OpenTrades cycles={[open]} />);

    await userEvent.click(screen.getByLabelText(`exit ${INTENT}`));
    await userEvent.click(screen.getByRole("button", { name: "keep it" }));

    expect(exit).not.toHaveBeenCalled();
    expect(screen.getByLabelText(`exit ${INTENT}`)).toBeEnabled();
  });

  it("is locked in spectator mode", () => {
    engine({ master: false });
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getByLabelText(`exit ${INTENT}`)).toBeDisabled();
    expect(screen.getByText("spectator: the console changes nothing")).toBeInTheDocument();
  });

  it("is locked under the kill switch and while execution is stopped", () => {
    engine({ killed: true });
    render(<OpenTrades cycles={[open]} />);
    expect(screen.getByLabelText(`exit ${INTENT}`)).toBeDisabled();
    expect(screen.getByText("the kill switch is engaged")).toBeInTheDocument();

    resetEngine();
    engine({ runState: "stopped" });
    render(<OpenTrades cycles={[open]} />);
    expect(screen.getAllByText("execution is stopped").length).toBeGreaterThan(0);
  });

  it("is locked for a box with no mark, because only an open box can be closed", () => {
    engine({ marked: false });
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getByLabelText(`exit ${INTENT}`)).toBeDisabled();
    expect(screen.getByText("only an open box can be closed by hand")).toBeInTheDocument();
  });

  it("says so while a request already stands", () => {
    engine({ requested: [INTENT] });
    render(<OpenTrades cycles={[open]} />);

    expect(screen.getByLabelText(`exit ${INTENT}`)).toBeDisabled();
    expect(screen.getByText("exit requested")).toBeInTheDocument();
  });

  it("surfaces a refusal from the engine instead of looking like it worked", async () => {
    vi.spyOn(api, "exit").mockRejectedValue(new Error("the box is already closing"));
    engine();
    render(<OpenTrades cycles={[open]} />);

    await userEvent.click(screen.getByLabelText(`exit ${INTENT}`));
    await userEvent.click(screen.getByLabelText(`confirm exit for ${INTENT}`));

    expect(await screen.findByText(/already closing/)).toBeInTheDocument();
  });
});
