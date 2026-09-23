import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Hint } from "./Hint";

/**
 * The control primitives the trade page is built from.
 *
 * Every one of them takes a value and an onChange. The draft is the single
 * source of truth: the only state a field keeps is the literal text in a numeric
 * box while it is being typed, which is a rendering concern rather than a second
 * copy of the value — see TypedInput for why that cannot be avoided.
 *
 * Money is stored in paise and shown in rupees. The conversion is here, once,
 * because doing it per panel is how a factor of a hundred gets into a live
 * entry gate.
 */
const PAISE_PER_RUPEE = 100;

export function rupeesOf(paise: number): string {
  return (paise / PAISE_PER_RUPEE).toFixed(2);
}

export function paiseOf(rupees: string): number | null {
  const trimmed = rupees.trim();
  if (trimmed === "") {
    return null;
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value < 0) {
    return null;
  }
  return Math.round(value * PAISE_PER_RUPEE);
}

/**
 * A text input over a parsed value, which is not the same thing as a controlled
 * input bound to that value.
 *
 * Binding directly does not work here. Every field below rejects input it cannot
 * parse, so while the value is the only state, an empty field re-renders as the
 * old number and the next keystroke lands in the middle of it: clearing `0.15`
 * and typing `0.2` produces `0.152`. Half the intermediate states of a decimal
 * are unparseable — `0.`, `0.0`, an empty box — and all of them are on the way
 * somewhere legitimate.
 *
 * So the typed text is held here and the parsed value is committed as soon as it
 * parses. The effect resyncs the text only when the value changes from outside —
 * a Reset, a profile load — and deliberately does not depend on `text`, because
 * running it on every keystroke is exactly the behaviour being fixed.
 */
export function TypedInput({
  label,
  value,
  render,
  parse,
  onCommit,
  disabled,
  invalid,
}: {
  label: string;
  value: number;
  render: (value: number) => string;
  parse: (text: string) => number | null;
  onCommit: (value: number) => void;
  disabled?: boolean;
  invalid?: boolean;
}) {
  const [text, setText] = useState(() => render(value));
  const typed = useRef(text);
  typed.current = text;

  useEffect(() => {
    if (parse(typed.current) !== value) {
      setText(render(value));
    }
    // Intentionally keyed on `value` alone: see the note above.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  const unparseable = parse(text) === null;

  return (
    <input
      className="rate"
      type="text"
      inputMode="decimal"
      aria-label={label}
      aria-invalid={invalid === true || unparseable}
      data-invalid={invalid === true || unparseable}
      value={text}
      disabled={disabled}
      onChange={(event) => {
        setText(event.target.value);
        const next = parse(event.target.value);
        if (next !== null) {
          onCommit(next);
        }
      }}
    />
  );
}

export function wholeNumber(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "" || !/^\d+$/.test(trimmed)) {
    return null;
  }
  const value = Number(trimmed);
  return Number.isSafeInteger(value) ? value : null;
}

export function Row({
  label,
  hint,
  note,
  children,
}: {
  label: string;
  hint?: string;
  note?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="field">
      <span className="field-label">
        {label}
        {hint === undefined ? null : <Hint label={label} text={hint} />}
      </span>
      <div className="field-control">{children}</div>
      {note === undefined ? null : <span className="field-note">{note}</span>}
    </div>
  );
}

export function MoneyField({
  label,
  hint,
  paise,
  onChange,
  disabled,
}: {
  label: string;
  hint?: string;
  paise: number;
  onChange: (paise: number) => void;
  disabled?: boolean;
}) {
  return (
    <Row label={label} hint={hint} note="rupees">
      <TypedInput
        label={label}
        value={paise}
        render={rupeesOf}
        parse={paiseOf}
        onCommit={onChange}
        disabled={disabled}
      />
    </Row>
  );
}

export function NumberField({
  label,
  hint,
  unit,
  value,
  min,
  max,
  onChange,
  disabled,
}: {
  label: string;
  hint?: string;
  unit?: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
  disabled?: boolean;
}) {
  return (
    <Row label={label} hint={hint} note={unit}>
      <TypedInput
        label={label}
        value={value}
        render={String}
        parse={wholeNumber}
        onCommit={onChange}
        disabled={disabled}
        invalid={value < min || value > max}
      />
    </Row>
  );
}

export function Choice<T extends string>({
  label,
  hint,
  value,
  options,
  onChange,
  disabled,
}: {
  label: string;
  hint?: string;
  value: T;
  options: { value: T; label: string; unavailable?: string }[];
  onChange: (value: T) => void;
  disabled?: boolean;
}) {
  return (
    <Row label={label} hint={hint}>
      <div className="segmented" role="radiogroup" aria-label={label}>
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={value === option.value}
            aria-label={`${label} ${option.label}`}
            data-on={value === option.value}
            disabled={disabled || option.unavailable !== undefined}
            title={option.unavailable}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </Row>
  );
}

export function Toggle({
  label,
  hint,
  value,
  onChange,
  disabled,
  reason,
}: {
  label: string;
  hint?: string;
  value: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
  reason?: string;
}) {
  return (
    <Row label={label} hint={hint} note={reason}>
      <button
        type="button"
        className="toggle"
        data-on={value}
        aria-label={`${label} ${value ? "on" : "off"}`}
        disabled={disabled}
        onClick={() => onChange(!value)}
      >
        {value ? "on" : "off"}
      </button>
    </Row>
  );
}

/** IST minutes-since-midnight, shown and typed as HH:MM. */
export function minuteOf(text: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(text.trim());
  if (match === null) {
    return null;
  }
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) {
    return null;
  }
  return hours * 60 + minutes;
}

export function clockOf(minute: number): string {
  const hours = Math.floor(minute / 60);
  const minutes = minute % 60;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}`;
}

export function TimeField({
  label,
  hint,
  minute,
  onChange,
  disabled,
}: {
  label: string;
  hint?: string;
  minute: number;
  onChange: (minute: number) => void;
  disabled?: boolean;
}) {
  return (
    <Row label={label} hint={hint} note="IST">
      <TypedInput
        label={label}
        value={minute}
        render={clockOf}
        parse={minuteOf}
        onCommit={onChange}
        disabled={disabled}
      />
    </Row>
  );
}
