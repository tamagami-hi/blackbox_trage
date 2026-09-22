import type { ReactNode } from "react";

export type Tone = "control" | "telemetry" | "ledger" | "reserved";

export function Panel({
  title,
  span,
  tone,
  aside,
  children,
}: {
  title: string;
  span?: number;
  tone?: Tone;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className={`panel span-${span ?? 3}`} data-tone={tone ?? "telemetry"}>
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
  paired,
}: {
  rows: [string, ReactNode][];
  tight?: boolean;
  paired?: boolean;
}) {
  return (
    <dl className={`facts${tight ? " tight" : ""}${paired ? " paired" : ""}`}>
      {rows.map(([label, value]) => (
        <div
          key={label}
          className={paired ? "pair" : undefined}
          style={paired ? undefined : { display: "contents" }}
        >
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
