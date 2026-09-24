import type { RuntimeEdgeView, RuntimeNode } from "../types/api";

export const RUNTIME_W = 640;
export const RUNTIME_H = 480;
export const NODE_W = 150;
export const NODE_H = 64;

export const SLOTS: Record<RuntimeNode, { x: number; y: number }> = {
  feed: { x: 20, y: 20 },
  selector: { x: 245, y: 20 },
  session: { x: 20, y: 150 },
  watcher: { x: 245, y: 150 },
  margin_sense: { x: 470, y: 150 },
  broker: { x: 20, y: 290 },
  executioner: { x: 245, y: 290 },
  collector: { x: 470, y: 290 },
  database: { x: 470, y: 400 },
};

export interface Line {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  anchor: "start" | "middle" | "end";
}

const LINES: Record<string, Line> = {
  "feed>selector": { x1: 170, y1: 52, x2: 243, y2: 52, anchor: "middle" },
  "selector>watcher": { x1: 300, y1: 84, x2: 300, y2: 148, anchor: "end" },
  "watcher>selector": { x1: 340, y1: 150, x2: 340, y2: 86, anchor: "start" },
  "margin_sense>watcher": { x1: 470, y1: 182, x2: 397, y2: 182, anchor: "middle" },
  "watcher>executioner": { x1: 300, y1: 214, x2: 300, y2: 288, anchor: "end" },
  "executioner>watcher": { x1: 340, y1: 290, x2: 340, y2: 216, anchor: "start" },
  "executioner>broker": { x1: 245, y1: 322, x2: 172, y2: 322, anchor: "middle" },
  "executioner>collector": { x1: 395, y1: 322, x2: 468, y2: 322, anchor: "middle" },
  "collector>database": { x1: 545, y1: 354, x2: 545, y2: 398, anchor: "start" },
};

export const edgeKey = (edge: Pick<RuntimeEdgeView, "from" | "to">): string =>
  `${edge.from}>${edge.to}`;

export const lineOf = (edge: RuntimeEdgeView): Line | undefined => LINES[edgeKey(edge)];

export function labelAt(line: Line): { x: number; y: number } {
  if (line.anchor === "middle") {
    return { x: (line.x1 + line.x2) / 2, y: line.y1 - 6 };
  }
  const offset = line.anchor === "end" ? -6 : 6;
  return { x: line.x1 + offset, y: (line.y1 + line.y2) / 2 + 3 };
}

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
