import type { Tone } from "../../components/Pill";
import type { NodeState } from "../../types/api";

export const STATE_WORD: Record<NodeState, string> = {
  bypassed: "bypassed",
  waiting: "waiting",
  ready: "ready",
  active: "active",
  blocked: "blocked",
  degraded: "degraded",
  recovering: "recovering",
  halted: "halted",
  not_built: "not built",
};

export const STATE_TONE: Record<NodeState, Tone> = {
  bypassed: "off",
  waiting: "off",
  ready: "neutral",
  active: "good",
  blocked: "warn",
  degraded: "warn",
  recovering: "busy",
  halted: "bad",
  not_built: "off",
};

export const MODE_TONE: Record<string, Tone> = { paper: "good", live: "live", idle: "off" };
