// Small pieces the panels share.
import type { ReactNode } from "react";
import { REASON_TEXT } from "@/lib/desk/rules";

export function Chips({ codes, chosen, onChange, label }: { codes: string[]; chosen: string[]; onChange: (next: string[]) => void; label: string }) {
  return (
    <fieldset className="dk-chips" data-need="reasons">
      <legend>{label}</legend>
      {codes.map((code) => {
        const on = chosen.includes(code);
        return (
          <button key={code} type="button" aria-pressed={on} className="dk-chip" onClick={() => onChange(on ? chosen.filter((c) => c !== code) : [...chosen, code])}>
            {REASON_TEXT[code] ?? code}
          </button>
        );
      })}
    </fieldset>
  );
}

export function Section({ title, children, aside }: { title: ReactNode; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="dk-section">
      <div className="dk-section-head">
        <h3 className="hc-heading">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  );
}

export function Words({ children }: { children: ReactNode }) {
  return <p className="dk-words">{children}</p>;
}

export function Facts({ rows }: { rows: [string, ReactNode][] }) {
  const shown = rows.filter(([, value]) => value !== null && value !== undefined && value !== "");
  return (
    <dl className="dk-facts">
      {shown.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
