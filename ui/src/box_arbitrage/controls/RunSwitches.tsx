import { memo } from "react";
import { Panel } from "../../components/Panel";
import type { SwitchKey } from "../../types/api";
import { SwitchList } from "../../panels/SwitchList";

const RUN_SWITCHES: readonly SwitchKey[] = ["engine_run", "engine_auto_start", "live_trading"];

export const RunSwitches = memo(function RunSwitches() {
  return (
    <Panel title="Run" span={6} tone="control">
      <SwitchList only={RUN_SWITCHES} compact />
    </Panel>
  );
});
