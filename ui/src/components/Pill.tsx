import type { DatabaseHealth, MarketState, Phase, StageStatus } from "../types/api";

export type Tone =
  | "neutral"
  | "good"
  | "busy"
  | "bad"
  | "warn"
  | "off"
  | "reset"
  | "live";

export function Pill({ tone, children }: { tone: Tone; children: string }) {
  return <span className={`pill ${tone}`}>{children}</span>;
}

export function phaseTone(phase: Phase): Tone {
  switch (phase) {
    case "ready":
    case "feed_connected":
      return "good";
    case "auth_failed":
    case "instruments_failed":
      return "bad";
    case "halted":
      return "live";
    case "reset":
      return "reset";
    case "feed_disconnected":
      return "warn";
    default:
      return "busy";
  }
}

export function marketTone(state: MarketState): Tone {
  switch (state) {
    case "open":
      return "good";
    case "pre_open":
      return "busy";
    case "post_close":
      return "warn";
    case "reset":
      return "reset";
    default:
      return "off";
  }
}

export function stageTone(status: StageStatus): Tone {
  switch (status) {
    case "done":
      return "good";
    case "running":
      return "busy";
    case "failed":
      return "bad";
    case "reset":
      return "reset";
    case "blocked":
      return "off";
    default:
      return "neutral";
  }
}

export function databaseTone(health: DatabaseHealth): Tone {
  switch (health) {
    case "ready":
      return "good";
    case "unreachable":
      return "bad";
    default:
      return "off";
  }
}

export function booleanTone(value: boolean): Tone {
  return value ? "good" : "off";
}
