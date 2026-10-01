import { useState } from "react";
import { ActivityLog } from "../panels/ActivityLog";
import { ControlSwitches } from "../panels/ControlSwitches";
import { DepthFeed } from "../panels/DepthFeed";
import { FeedTelemetry } from "../panels/FeedTelemetry";
import { LatencyUniverse } from "../panels/LatencyUniverse";
import { Limits } from "../panels/Limits";
import { LivePipeline } from "../panels/LivePipeline";
import { LoginPanel } from "../dhan/LoginPanel";
import { StatusStrip } from "../panels/StatusStrip";
import { SubscriptionTelemetry } from "../panels/SubscriptionTelemetry";
import { NodeReport } from "../box_arbitrage/controls/NodeReport";
import { RuntimeFlow } from "../box_arbitrage/flowchart/RuntimeFlow";
import type { RuntimeNode } from "../types/api";

export function EngineMasterControl() {
  const [selected, setSelected] = useState<RuntimeNode | null>(null);
  return (
    <div className="grid">
      <StatusStrip />
      <ControlSwitches />
      <LoginPanel />
      <SubscriptionTelemetry />
      <LivePipeline />
      <FeedTelemetry />
      <DepthFeed />
      <LatencyUniverse />
      <RuntimeFlow selected={selected} onSelect={setSelected} span={12} />
      <NodeReport selected={selected} onSelect={setSelected} span={12} />
      <Limits />
      <ActivityLog />
    </div>
  );
}
