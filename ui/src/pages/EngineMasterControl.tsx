import { ActivityLog } from "../panels/ActivityLog";
import { ControlSwitches } from "../panels/ControlSwitches";
import { EngineTelemetry } from "../panels/EngineTelemetry";
import { FeedTelemetry } from "../panels/FeedTelemetry";
import { LatencyUniverse } from "../panels/LatencyUniverse";
import { Limits } from "../panels/Limits";
import { LivePipeline } from "../panels/LivePipeline";
import { LoginPanel } from "../panels/LoginPanel";
import { SubscriptionTelemetry } from "../panels/SubscriptionTelemetry";
import { Tariffs } from "../panels/Tariffs";
import { TradingEngine } from "../panels/TradingEngine";

export function EngineMasterControl() {
  return (
    <div className="grid">
      <ControlSwitches />
      <Limits />
      <EngineTelemetry />
      <FeedTelemetry />
      <SubscriptionTelemetry />
      <LoginPanel />
      <LatencyUniverse />
      <LivePipeline />
      <TradingEngine />
      <Tariffs />
      <ActivityLog />
    </div>
  );
}
