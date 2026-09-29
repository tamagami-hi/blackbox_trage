import { ActivityLog } from "../panels/ActivityLog";
import { ControlSwitches } from "../panels/ControlSwitches";
import { DepthFeed } from "../panels/DepthFeed";
import { EngineTelemetry } from "../panels/EngineTelemetry";
import { FeedTelemetry } from "../panels/FeedTelemetry";
import { LatencyUniverse } from "../panels/LatencyUniverse";
import { Limits } from "../panels/Limits";
import { LivePipeline } from "../panels/LivePipeline";
import { LoginPanel } from "../dhan/LoginPanel";
import { SubscriptionTelemetry } from "../panels/SubscriptionTelemetry";
import { TradingEngine } from "../box_arbitrage/panels/TradingEngine";

export function EngineMasterControl() {
  return (
    <div className="grid">
      <ControlSwitches />
      <Limits />
      <EngineTelemetry />
      <FeedTelemetry />
      <DepthFeed />
      <SubscriptionTelemetry />
      <LoginPanel />
      <LatencyUniverse />
      <LivePipeline />
      <TradingEngine />
      <ActivityLog />
    </div>
  );
}
