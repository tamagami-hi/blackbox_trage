import { memo } from "react";
import { Choice, MoneyField, NumberField, Toggle } from "../../components/Field";
import { useEngine } from "../../stores/engine";
import type { Duplication } from "../../types/api";
import { ControlPanel, FieldPair } from "./ControlPanel";

const MIN_HEARTBEAT_MS = 5;
const MAX_HEARTBEAT_MS = 1_000;
const MAX_DEPTH_PAD_PERCENT = 90;

function DepthPadMetric() {
  const thinned = useEngine((store) => store.snapshot?.watcher.depth_thinned ?? 0);
  const applied = useEngine((store) => store.snapshot?.watcher.depth_pad_percent ?? 0);
  return (
    <p className="muted" aria-label="depth pad metric">
      {`strikes the ${applied}% pad left too thin for the size in the latest pass: ${thinned}`}
    </p>
  );
}

function ArmsMetric() {
  const watcher = useEngine((store) => store.snapshot?.watcher ?? null);
  if (watcher === null || !watcher.configured) {
    return null;
  }
  return (
    <p className="muted" aria-label="arms metric">
      {`this pass: touch ${watcher.touch_qualified} of ${watcher.touch_evaluated}, best ${
        watcher.touch_best_net ?? "—"
      } · depth ${watcher.depth_qualified} of ${watcher.depth_evaluated}, best ${
        watcher.depth_best_net ?? "—"
      }`}
    </p>
  );
}

export const StageOneControls = memo(function StageOneControls() {
  return (
    <ControlPanel title="Stage 1 · 5 levels">
      {({ watcher, setWatcher }) => (
        <>
          <Toggle
            label="quantity awareness"
            hint="On, an entry must be backed by real depth for the whole size. Off evaluates the touch alone. Both arms are computed every pass; this selects which one may authorise. Live trading enters only on the depth-aware arm."
            value={watcher.quantity_aware}
            onChange={(quantity_aware) => setWatcher({ quantity_aware })}
            reason={
              watcher.quantity_aware
                ? "five-level depth authorises"
                : "the touch authorises, with no quantity sufficiency"
            }
          />
          <ArmsMetric />
          <FieldPair>
            <MoneyField
              label="entry gate"
              hint="Expected net for the whole box, after both slippage allowances and the safety buffer. Not gross."
              paise={watcher.entry_gate_paise}
              onChange={(entry_gate_paise) => setWatcher({ entry_gate_paise })}
            />
            <MoneyField
              label="entry gate per unit"
              hint="Scales the entry gate with the box's quantity: the gate is the larger of the flat amount and this rate times lot size times lots. 0 keeps the flat gate alone. Evens out underlyings whose lot sizes differ."
              paise={watcher.entry_gate_per_unit_paise ?? 0}
              onChange={(entry_gate_per_unit_paise) => setWatcher({ entry_gate_per_unit_paise })}
            />
          </FieldPair>
          <FieldPair>
            <MoneyField
              label="safety buffer"
              hint="A flat deduction from expected net. Not margin and not a realised fee."
              paise={watcher.safety_buffer_paise}
              onChange={(safety_buffer_paise) => setWatcher({ safety_buffer_paise })}
            />
            <MoneyField
              label="safety buffer per unit"
              hint="The buffer is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat buffer alone."
              paise={watcher.safety_buffer_per_unit_paise ?? 0}
              onChange={(safety_buffer_per_unit_paise) =>
                setWatcher({ safety_buffer_per_unit_paise })
              }
            />
          </FieldPair>
          <FieldPair>
            <MoneyField
              label="entry slippage"
              hint="Deducted from expected net at the gate. Dropped after the fill, because the real deterioration is already inside the filled debit."
              paise={watcher.entry_slippage_paise}
              onChange={(entry_slippage_paise) => setWatcher({ entry_slippage_paise })}
            />
            <MoneyField
              label="entry slippage per unit"
              hint="The entry allowance is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat allowance alone."
              paise={watcher.entry_slippage_per_unit_paise ?? 0}
              onChange={(entry_slippage_per_unit_paise) =>
                setWatcher({ entry_slippage_per_unit_paise })
              }
            />
          </FieldPair>
          <FieldPair>
            <MoneyField
              label="exit slippage"
              hint="Deducted at the gate and again in the exit predicates. Configured separately from entry on purpose."
              paise={watcher.exit_slippage_paise}
              onChange={(exit_slippage_paise) => setWatcher({ exit_slippage_paise })}
            />
            <MoneyField
              label="exit slippage per unit"
              hint="The exit allowance, at the gate and in the exit predicates, is the larger of the flat amount and this rate times the box's quantity. 0 keeps the flat allowance alone."
              paise={watcher.exit_slippage_per_unit_paise ?? 0}
              onChange={(exit_slippage_per_unit_paise) =>
                setWatcher({ exit_slippage_per_unit_paise })
              }
            />
          </FieldPair>
          <NumberField
            label="depth pad"
            hint="Before the depth-aware arm walks a leg's book, every level's quantity is cut by this share, rounded down, so the box qualifies only if the whole size fits the thinner book, and the limit reaches as deep as that walk needs. It allows for other traders taking the same levels first. The touch arm ignores size, so the pad does not touch it."
            unit="%"
            value={watcher.depth_pad_percent ?? 0}
            min={0}
            max={MAX_DEPTH_PAD_PERCENT}
            onChange={(depth_pad_percent) => setWatcher({ depth_pad_percent })}
          />
          <DepthPadMetric />
          <NumberField
            label="heartbeat"
            hint="How often the latest snapshot is evaluated. An overrun skips the backlog rather than queueing it."
            unit="ms"
            value={watcher.heartbeat_ms}
            min={MIN_HEARTBEAT_MS}
            max={MAX_HEARTBEAT_MS}
            onChange={(heartbeat_ms) => setWatcher({ heartbeat_ms })}
          />
          <Choice<Duplication>
            label="duplication"
            hint="One per underlying: only the box with the highest expected net (the most profit after every charge, slippage allowance and the safety buffer) may enter, and none while a box on that underlying is open, closing, unwinding or in flight. Multiple per underlying: every box that clears the gate may enter, one per strike pair in its better direction, and a pair already open or in flight in either direction is not priced again until that box is finished; headroom goes to the highest expected nets first."
            value={watcher.duplication}
            options={[
              { value: "highest_expected_net", label: "one per underlying, max profit" },
              { value: "multiple_per_underlying", label: "multiple per underlying" },
            ]}
            onChange={(duplication) => setWatcher({ duplication })}
          />
        </>
      )}
    </ControlPanel>
  );
});
