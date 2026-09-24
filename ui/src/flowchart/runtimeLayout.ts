import type { RuntimeEdgeView, RuntimeNode } from "../types/api";

export const RUNTIME_W = 720;
export const RUNTIME_H = 510;
export const NODE_W = 160;
export const NODE_H = 64;

const COLUMN = [20, 280, 540] as const;
const ROW = [20, 150, 290, 430] as const;

export const SLOTS: Record<RuntimeNode, { x: number; y: number }> = {
  session: { x: COLUMN[0], y: ROW[0] },
  margin_sense: { x: COLUMN[2], y: ROW[0] },
  feed: { x: COLUMN[0], y: ROW[1] },
  selector: { x: COLUMN[1], y: ROW[1] },
  watcher: { x: COLUMN[2], y: ROW[1] },
  broker: { x: COLUMN[1], y: ROW[2] },
  executioner: { x: COLUMN[2], y: ROW[2] },
  database: { x: COLUMN[0], y: ROW[3] },
  collector: { x: COLUMN[1], y: ROW[3] },
  telegram: { x: COLUMN[2], y: ROW[3] },
};

export interface Line {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  lx: number;
  ly: number;
  anchor: "start" | "middle" | "end";
}

const LINES: Record<string, Line> = {
  "feed>selector": { x1: 180, y1: 182, x2: 278, y2: 182, lx: 229, ly: 176, anchor: "middle" },
  "selector>watcher": { x1: 440, y1: 172, x2: 538, y2: 172, lx: 489, ly: 166, anchor: "middle" },
  "watcher>selector": { x1: 538, y1: 194, x2: 442, y2: 194, lx: 489, ly: 208, anchor: "middle" },
  "margin_sense>watcher": { x1: 620, y1: 84, x2: 620, y2: 148, lx: 626, ly: 120, anchor: "start" },
  "watcher>executioner": { x1: 600, y1: 214, x2: 600, y2: 288, lx: 594, ly: 254, anchor: "end" },
  "executioner>watcher": { x1: 640, y1: 288, x2: 640, y2: 216, lx: 646, ly: 254, anchor: "start" },
  "executioner>broker": { x1: 538, y1: 322, x2: 442, y2: 322, lx: 489, ly: 316, anchor: "middle" },
  "executioner>collector": { x1: 560, y1: 354, x2: 404, y2: 428, lx: 470, ly: 384, anchor: "end" },
  "collector>database": { x1: 278, y1: 462, x2: 182, y2: 462, lx: 229, ly: 456, anchor: "middle" },
  "collector>telegram": { x1: 440, y1: 462, x2: 538, y2: 462, lx: 489, ly: 456, anchor: "middle" },
};

export const edgeKey = (edge: Pick<RuntimeEdgeView, "from" | "to">): string =>
  `${edge.from}>${edge.to}`;

export const lineOf = (edge: RuntimeEdgeView): Line | undefined => LINES[edgeKey(edge)];

export function advanced(
  previous: ReadonlyMap<string, number>,
  edges: RuntimeEdgeView[],
  mode: string,
): string[] {
  return edges
    .filter((edge) => edge.count !== null)
    .filter((edge) => edge.to !== "broker" || mode === "live")
    .filter((edge) => {
      const before = previous.get(edgeKey(edge));
      return before !== undefined && (edge.count ?? 0) > before;
    })
    .map(edgeKey);
}

export function counts(edges: RuntimeEdgeView[]): Map<string, number> {
  return new Map(
    edges.flatMap((edge) => (edge.count === null ? [] : [[edgeKey(edge), edge.count]])),
  );
}
