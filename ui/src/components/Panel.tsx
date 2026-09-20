import type { ReactNode } from "react";

export type Tone = "control" | "telemetry" | "ledger" | "reserved";

export function Panel({
  title,
  span,
  tone,
  actionable,
  aside,
  children,
}: {
  title: string;
  span?: number;
  tone?: Tone;
  actionable?: boolean;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section
      className={`panel span-${span ?? 3}${actionable ? " actionable" : ""}`}
      data-tone={tone ?? "telemetry"}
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

export function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="group">
      <span className="group-label">{label}</span>
      {children}
    </div>
  );
}

export function Facts({
  rows,
  tight,
}: {
  rows: [string, ReactNode][];
  tight?: boolean;
}) {
  return (
    <dl className={tight ? "facts tight" : "facts"}>
      {rows.map(([label, value]) => (
        <div key={label} style={{ display: "contents" }}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
