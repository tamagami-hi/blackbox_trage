import { ActivityLog } from "../panels/ActivityLog";
import { Algorithms } from "../panels/Algorithms";
import { ControlSwitches } from "../panels/ControlSwitches";
import { FeedTelemetry } from "../panels/FeedTelemetry";
import { LatencyUniverse } from "../panels/LatencyUniverse";
import { Limits } from "../panels/Limits";
import { LivePipeline } from "../panels/LivePipeline";
import { TokenPanel } from "../dhan/TokenPanel";
import { SpecialHolidays, SpecialSessions } from "../panels/MarketCalendar";
import { StatusStrip } from "../panels/StatusStrip";
import { SubscriptionTelemetry } from "../panels/SubscriptionTelemetry";

export function EngineMasterControl() {
  return (
    <div className="grid">
      <StatusStrip />
      <ControlSwitches />
      <TokenPanel />
      <SubscriptionTelemetry />
      <LivePipeline />
      <FeedTelemetry />
      <LatencyUniverse />
      <Algorithms />
      <Limits />
      <SpecialHolidays />
      <SpecialSessions />
      <ActivityLog />
    </div>
  );
}
