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

export function EngineMasterControl() {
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
      <Limits />
      <ActivityLog />
    </div>
  );
}
