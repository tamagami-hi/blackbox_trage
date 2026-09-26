import { memo } from "react";
import { Panel } from "../components/Panel";
import { SwitchList } from "./SwitchList";
import { TelegramControl } from "../telegram/TelegramControl";

export const ControlSwitches = memo(function ControlSwitches() {
  return (
    <Panel title="Control switches" span={3} tone="control">
      <SwitchList />
      <TelegramControl />
    </Panel>
  );
});
