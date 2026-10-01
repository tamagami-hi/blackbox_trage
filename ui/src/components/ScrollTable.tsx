import { useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";

export const VISIBLE_ROWS = 8;
export const TELEMETRY_ROWS = 15;

export function rowCount(rows: number, order?: string): string {
  const counted = rows === 1 ? "1 row" : `${rows} rows`;
  return order === undefined ? counted : `${counted}, ${order}`;
}

export function heightOf(frame: HTMLElement, visibleRows: number): number | null {
  const rows = [...frame.querySelectorAll("tbody > tr")].slice(0, visibleRows);
  if (rows.length < visibleRows) {
    return null;
  }
  const head = frame.querySelector("thead")?.getBoundingClientRect().height ?? 0;
  const body = rows.reduce((sum, row) => sum + row.getBoundingClientRect().height, 0);
  return Math.ceil(head + body) + 2;
}

function useVisibleHeight(visibleRows: number, rows: number) {
  const frame = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState<number | null>(null);
  useLayoutEffect(() => {
    const node = frame.current;
    if (node === null) {
      return undefined;
    }
    const measure = () => setHeight(heightOf(node, visibleRows));
    measure();
    if (typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [visibleRows, rows]);
  return { frame, height };
}

export function ScrollTable({
  className,
  rows,
  order,
  framed = false,
  visibleRows = VISIBLE_ROWS,
  grown = false,
  children,
}: {
  className: string;
  rows: number;
  order?: string;
  framed?: boolean;
  visibleRows?: number;
  grown?: boolean;
  children: ReactNode;
}) {
  const { frame, height } = useVisibleHeight(visibleRows, rows);
  const style = {
    "--visible-rows": visibleRows,
    ...(height === null || grown ? {} : { maxHeight: `${height}px` }),
  } as CSSProperties;
  return (
    <div className="scroll-table-block">
      <div
        ref={frame}
        className={framed ? "scroll-table box-table-wrap" : "scroll-table"}
        data-visible-rows={visibleRows}
        data-grown={grown}
        style={style}
      >
        <table className={className}>{children}</table>
      </div>
      <p className="scroll-table-count">{rowCount(rows, order)}</p>
    </div>
  );
}
