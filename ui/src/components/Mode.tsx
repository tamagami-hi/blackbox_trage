import type { ReactNode } from "react";

export type TradeMode = "live" | "paper";

export const MODES: TradeMode[] = ["live", "paper"];

const LABEL: Record<TradeMode, string> = {
  live: "LIVE · real money",
  paper: "PAPER · simulated",
};

const SHORT: Record<TradeMode, string> = { live: "LIVE", paper: "PAPER" };

export function modeOf(mode: string): TradeMode {
  return mode === "live" ? "live" : "paper";
}

export function ModeBadge({ mode, short }: { mode: TradeMode; short?: boolean }) {
  return (
    <span className={`mode-badge mode-badge--${mode}`}>{short ? SHORT[mode] : LABEL[mode]}</span>
  );
}

export function ModeBlock({ mode, children }: { mode: TradeMode; children: ReactNode }) {
  return (
    <section className={`mode-block mode-block--${mode}`} aria-label={LABEL[mode]}>
      <ModeBadge mode={mode} />
      {children}
    </section>
  );
}

export function ModeSplit({ render }: { render: (mode: TradeMode) => ReactNode }) {
  return (
    <div className="mode-split">
      {MODES.map((mode) => (
        <ModeBlock key={mode} mode={mode}>
          {render(mode)}
        </ModeBlock>
      ))}
    </div>
  );
}
