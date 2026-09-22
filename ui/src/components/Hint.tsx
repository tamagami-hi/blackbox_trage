import { useCallback, useEffect, useId, useRef, useState } from "react";

export const DWELL_MS = 5000;
const STILL_PX = 3;

export function shouldRestart(
  from: { x: number; y: number },
  to: { x: number; y: number },
): boolean {
  return Math.abs(to.x - from.x) > STILL_PX || Math.abs(to.y - from.y) > STILL_PX;
}

export function Hint({
  label,
  text,
  dwell = DWELL_MS,
}: {
  label: string;
  text: string;
  dwell?: number;
}) {
  const id = useId();
  const [shown, setShown] = useState(false);
  const [at, setAt] = useState<{ top: number; left: number } | null>(null);
  const timer = useRef<number | null>(null);
  const origin = useRef<{ x: number; y: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);

  const clear = useCallback(() => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  const place = useCallback(() => {
    const box = button.current?.getBoundingClientRect();
    if (box === undefined) {
      return;
    }
    setAt({ top: box.bottom + 8, left: Math.min(box.left, window.innerWidth - 340) });
  }, []);

  const arm = useCallback(() => {
    clear();
    timer.current = window.setTimeout(() => {
      place();
      setShown(true);
    }, dwell);
  }, [clear, place, dwell]);

  const dismiss = useCallback(() => {
    clear();
    origin.current = null;
    setShown(false);
  }, [clear]);

  useEffect(() => clear, [clear]);

  useEffect(() => {
    if (!shown) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        dismiss();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [shown, dismiss]);

  return (
    <>
      <button
        ref={button}
        type="button"
        className="switch-help"
        aria-label={`explain ${label}`}
        aria-describedby={shown ? id : undefined}
        aria-expanded={shown}
        onPointerEnter={(event) => {
          origin.current = { x: event.clientX, y: event.clientY };
          arm();
        }}
        onPointerMove={(event) => {
          const next = { x: event.clientX, y: event.clientY };
          if (origin.current !== null && shouldRestart(origin.current, next)) {
            origin.current = next;
            if (!shown) {
              arm();
            }
          }
        }}
        onPointerLeave={dismiss}
        onFocus={() => {
          place();
          setShown(true);
        }}
        onBlur={dismiss}
      >
        ?
      </button>
      {shown && at !== null ? (
        <span
          id={id}
          role="tooltip"
          className="hint-bubble"
          style={{ top: `${at.top}px`, left: `${at.left}px` }}
        >
          <span className="hint-title">{label}</span>
          {text}
        </span>
      ) : null}
    </>
  );
}
