import type { ReactNode } from "react";

export function Panel({
  title,
  span,
  actionable,
  aside,
  children,
}: {
  title: string;
  span?: number;
  actionable?: boolean;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section
      className={`panel span-${span ?? 3}${actionable ? " actionable" : ""}`}
    >
      <div className="panel-head">
        <h2>{title}</h2>
        <span className="rule" />
        {aside}
      </div>
      {children}
    </section>
  );
}

export function Facts({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <dl className="facts">
      {rows.map(([label, value]) => (
        <div key={label} style={{ display: "contents" }}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
