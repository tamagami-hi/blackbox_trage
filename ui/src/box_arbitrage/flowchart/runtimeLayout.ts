import type { RuntimeEdgeView, RuntimeNode } from "../../types/api";

export const RUNTIME_W = 1080;
export const RUNTIME_H = 494;
export const NODE_W = 160;
export const NODE_H = 64;

const COLUMN = [20, 300, 580, 860] as const;
const ROW = [20, 150, 280, 410] as const;

export const SLOTS: Record<RuntimeNode, { x: number; y: number }> = {
  session: { x: COLUMN[0], y: ROW[0] },
  feed: { x: COLUMN[1], y: ROW[0] },
  order_updates: { x: COLUMN[3], y: ROW[0] },
  selector: { x: COLUMN[0], y: ROW[1] },
  margin_sense: { x: COLUMN[1], y: ROW[1] },
  watcher: { x: COLUMN[2], y: ROW[1] },
  pre_trade: { x: COLUMN[3], y: ROW[1] },
  broker: { x: COLUMN[1], y: ROW[2] },
  executioner: { x: COLUMN[2], y: ROW[2] },
  database: { x: COLUMN[1], y: ROW[3] },
  collector: { x: COLUMN[2], y: ROW[3] },
  telegram: { x: COLUMN[3], y: ROW[3] },
};

export const LANES: { label: string; y: number }[] = [
  { label: "Dhan's websockets", y: 13 },
  { label: "decisions", y: 143 },
  { label: "outcomes", y: 403 },
];

export interface Line {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  lx: number;
  ly: number;
  anchor: "start" | "middle" | "end";
  points?: string;
}

const LINES: Record<string, Line> = {
  "session>feed": { x1: 180, y1: 52, x2: 298, y2: 52, lx: 240, ly: 46, anchor: "middle" },
  "feed>selector": { x1: 305, y1: 84, x2: 177, y2: 148, lx: 240, ly: 112, anchor: "middle" },
  "feed>watcher": { x1: 455, y1: 84, x2: 583, y2: 148, lx: 520, ly: 112, anchor: "middle" },
  "selector>margin_sense": { x1: 180, y1: 182, x2: 298, y2: 182, lx: 240, ly: 176, anchor: "middle" },
  "margin_sense>watcher": { x1: 460, y1: 182, x2: 578, y2: 182, lx: 520, ly: 176, anchor: "middle" },
  "watcher>pre_trade": { x1: 740, y1: 170, x2: 858, y2: 170, lx: 800, ly: 164, anchor: "middle" },
  "pre_trade>watcher": { x1: 860, y1: 196, x2: 742, y2: 196, lx: 800, ly: 210, anchor: "middle" },
  "pre_trade>executioner": { x1: 940, y1: 214, x2: 742, y2: 312, lx: 840, ly: 306, anchor: "middle", points: "940,214 940,312 742,312" },
  "order_updates>executioner": { x1: 1020, y1: 52, x2: 742, y2: 330, lx: 900, ly: 346, anchor: "middle", points: "1020,52 1064,52 1064,330 742,330" },
  "executioner>watcher": { x1: 640, y1: 278, x2: 640, y2: 216, lx: 634, ly: 250, anchor: "end" },
  "executioner>broker": { x1: 580, y1: 312, x2: 462, y2: 312, lx: 520, ly: 306, anchor: "middle" },
  "executioner>collector": { x1: 660, y1: 344, x2: 660, y2: 408, lx: 666, ly: 380, anchor: "start" },
  "collector>database": { x1: 580, y1: 442, x2: 462, y2: 442, lx: 520, ly: 436, anchor: "middle" },
  "collector>telegram": { x1: 740, y1: 442, x2: 858, y2: 442, lx: 800, ly: 436, anchor: "middle" },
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
    .filter((edge) => edge.enabled !== false)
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
