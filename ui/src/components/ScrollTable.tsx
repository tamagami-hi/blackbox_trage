import type { ReactNode } from "react";

export const VISIBLE_ROWS = 8;

export function rowCount(rows: number, order?: string): string {
  const counted = rows === 1 ? "1 row" : `${rows} rows`;
  return order === undefined ? counted : `${counted}, ${order}`;
}

export function ScrollTable({
  className,
  rows,
  order,
  framed = false,
  children,
}: {
  className: string;
  rows: number;
  order?: string;
  framed?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="scroll-table-block">
      <div
        className={framed ? "scroll-table box-table-wrap" : "scroll-table"}
        data-visible-rows={VISIBLE_ROWS}
      >
        <table className={className}>{children}</table>
      </div>
      <p className="scroll-table-count">{rowCount(rows, order)}</p>
    </div>
  );
}
