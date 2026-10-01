import type { ReactNode } from "react";
import { Panel } from "../../components/Panel";
import { useProfile } from "../stores/profile";
import type {
  ExecutionSettings,
  ExitSettings,
  MarginSettings,
  SelectorSettings,
  WatcherSettings,
} from "../../types/api";

export interface Groups {
  selector: SelectorSettings;
  margin: MarginSettings;
  watcher: WatcherSettings;
  execution: ExecutionSettings;
  exits: ExitSettings;
  setSelector: (change: Partial<SelectorSettings>) => void;
  setMargin: (change: Partial<MarginSettings>) => void;
  setWatcher: (change: Partial<WatcherSettings>) => void;
  setExecution: (change: Partial<ExecutionSettings>) => void;
  setExits: (change: Partial<ExitSettings>) => void;
}

function useGroups(): Groups | "none" | "missing" {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);
  if (draft === null) {
    return "none";
  }
  const selector = draft.selector as SelectorSettings | undefined;
  const margin = draft.margin as MarginSettings | undefined;
  const watcher = draft.watcher as WatcherSettings | undefined;
  const execution = draft.execution as ExecutionSettings | undefined;
  const exits = draft.exits as ExitSettings | undefined;
  if (
    selector === undefined ||
    margin === undefined ||
    watcher === undefined ||
    execution === undefined ||
    exits === undefined
  ) {
    return "missing";
  }
  return {
    selector,
    margin,
    watcher,
    execution,
    exits,
    setSelector: (change) => edit((held) => ({ ...held, selector: { ...selector, ...change } })),
    setMargin: (change) => edit((held) => ({ ...held, margin: { ...margin, ...change } })),
    setWatcher: (change) => edit((held) => ({ ...held, watcher: { ...watcher, ...change } })),
    setExecution: (change) =>
      edit((held) => ({ ...held, execution: { ...execution, ...change } })),
    setExits: (change) => edit((held) => ({ ...held, exits: { ...exits, ...change } })),
  };
}

export function ControlPanel({
  title,
  children,
}: {
  title: string;
  children: (groups: Groups) => ReactNode;
}) {
  const groups = useGroups();
  if (groups === "none") {
    return (
      <Panel title={title} span={6} tone="control">
        <p className="muted">no profile is loaded</p>
      </Panel>
    );
  }
  if (groups === "missing") {
    return (
      <Panel title={title} span={6} tone="control">
        <p className="error">
          this profile is missing a group the console edits, so it is shown rather than guessed at
        </p>
      </Panel>
    );
  }
  return (
    <Panel title={title} span={6} tone="control">
      {children(groups)}
    </Panel>
  );
}

export function FieldPair({ children }: { children: ReactNode }) {
  return <div className="field-pair">{children}</div>;
}
