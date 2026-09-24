import { memo } from "react";
import { Choice, MoneyField, NumberField } from "../../components/Field";
import { Group, Panel } from "../../components/Panel";
import { useProfile } from "../../stores/profile";
import type { ExitFloor, ExitSettings } from "../../types/api";

const MAX_EXPIRY_SAFETY_MINUTES = 360;

export const ExitControls = memo(function ExitControls() {
  const draft = useProfile((store) => store.draft);
  const edit = useProfile((store) => store.edit);

  if (draft === null) {
    return (
      <Panel title="Exits" span={6} tone="control">
        <p className="muted">no profile is loaded</p>
      </Panel>
    );
  }

  const exits = draft.exits as ExitSettings | undefined;
  if (exits === undefined) {
    return (
      <Panel title="Exits" span={6} tone="control">
        <p className="error">this profile carries no exits group</p>
      </Panel>
    );
  }

  const set = (change: Partial<ExitSettings>) =>
    edit((held) => ({ ...held, exits: { ...exits, ...change } }));

  return (
    <Panel title="Exits" span={6} tone="control">
      <p className="muted">
        These decide when an exit is worth taking. Neither drain asks the question:
        the 15:20 window and a kill both close everything, profit or loss.
      </p>

      <Group label="Convergence">
        <MoneyField
          label="convergence floor"
          hint="Below this remaining edge the box is treated as converged and closing is preferred to holding."
          paise={exits.convergence_floor_paise}
          onChange={(convergence_floor_paise) => set({ convergence_floor_paise })}
        />
        <NumberField
          label="convergence fraction"
          hint="The share of the original edge that must have converged before the floor applies."
          unit="%"
          value={exits.convergence_percent}
          min={0}
          max={100}
          onChange={(convergence_percent) => set({ convergence_percent })}
        />
      </Group>

      <Group label="Profit capture">
        <NumberField
          label="capture fraction"
          hint="The share of the entry's expected net that, once realisable, triggers a capture exit."
          unit="%"
          value={exits.profit_capture_percent}
          min={0}
          max={100}
          onChange={(profit_capture_percent) => set({ profit_capture_percent })}
        />
        <NumberField
          label="minimum capture ratio"
          hint="A floor on how much of the expected net a capture must actually realise."
          unit="%"
          value={exits.minimum_capture_percent}
          min={0}
          max={100}
          onChange={(minimum_capture_percent) => set({ minimum_capture_percent })}
        />
        <MoneyField
          label="minimum exit net"
          hint="An absolute floor. An exit worth less than this is not worth its own charges."
          paise={exits.minimum_exit_net_paise}
          onChange={(minimum_exit_net_paise) => set({ minimum_exit_net_paise })}
        />
        <MoneyField
          label="minimum exit net per unit"
          hint="Scales the floor with the box's quantity: the floor is the larger of the flat amount and this rate times lot size times lots. 0 keeps the flat floor alone."
          paise={exits.minimum_exit_net_per_unit_paise ?? 0}
          onChange={(minimum_exit_net_per_unit_paise) =>
            set({ minimum_exit_net_per_unit_paise })
          }
        />
        <Choice<ExitFloor>
          label="floor basis"
          hint="Whether the floors are measured against the realisable net, which carries the exit slippage allowance, or the net without it."
          value={exits.floor}
          options={[
            { value: "realisable_net", label: "realisable net" },
            { value: "net", label: "net" },
          ]}
          onChange={(floor) => set({ floor })}
        />
      </Group>

      <Group label="Expiry safety">
        <NumberField
          label="expiry safety"
          hint="How many minutes before the 15:30 close on its expiry day a box is closed regardless of economics, when no profitable exit has fired first. 210 of 215 underlyings settle physically, so this is a delivery guard rather than a preference. Zero opens the window only at the close."
          unit="minutes"
          value={exits.expiry_safety_minutes}
          min={0}
          max={MAX_EXPIRY_SAFETY_MINUTES}
          onChange={(expiry_safety_minutes) => set({ expiry_safety_minutes })}
        />
      </Group>
    </Panel>
  );
});
