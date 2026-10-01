export type NodeState =
  | "bypassed"
  | "waiting"
  | "ready"
  | "active"
  | "blocked"
  | "degraded"
  | "recovering"
  | "halted"
  | "not_built";

export type RuntimeNode =
  | "feed"
  | "depth"
  | "order_updates"
  | "selector"
  | "margin_sense"
  | "watcher"
  | "stage_two"
  | "pre_trade"
  | "executioner"
  | "broker"
  | "collector"
  | "database"
  | "telegram"
  | "session";

export interface RuntimeNodeView {
  node: RuntimeNode;
  label: string;
  state: NodeState;
  reason: string;
  facts: [string, string][];
}

export interface RuntimeEdgeView {
  from: RuntimeNode;
  to: RuntimeNode;
  carries: string;
  count: number | null;
  enabled: boolean;
}

export interface RuntimeView {
  mode: string;
  nodes: RuntimeNodeView[];
  edges: RuntimeEdgeView[];
}
