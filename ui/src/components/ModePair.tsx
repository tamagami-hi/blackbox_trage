import type { AlgorithmMode } from "../types/api";

const MODES: readonly AlgorithmMode[] = ["paper", "live"];

export function ModePair({
  label,
  selected,
  disabled,
  reason,
  onSelect,
}: {
  label: string;
  selected: AlgorithmMode | null;
  disabled: boolean;
  reason: string | null;
  onSelect: (mode: AlgorithmMode) => void;
}) {
  return (
    <div className="mode-pair" role="radiogroup" aria-label={`${label} mode`}>
      {MODES.map((mode) => {
        const chosen = selected === mode;
        const refused = !chosen && reason !== null;
        return (
          <button
            key={mode}
            type="button"
            role="radio"
            aria-checked={chosen}
            data-danger={mode === "live"}
            disabled={disabled || refused}
            title={refused ? reason : undefined}
            onClick={() => {
              if (!chosen) {
                onSelect(mode);
              }
            }}
          >
            {mode}
          </button>
        );
      })}
    </div>
  );
}
