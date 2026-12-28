"use client";

// Name, second look, appeals and which checks run. One save for all of it.
import { useState } from "react";
import { saveSettings } from "@/lib/actions/program-settings";
import type { Settings } from "@/lib/types";
import { NOBODY_CONFIRMS } from "@/lib/roles";
import { Badge, Button, Callout, Card } from "../ui";
import { Problem, useAct } from "../useAct";
import { settingsForm } from "@/lib/settings";

export function SettingsForm({ slug, csrf, initial, alone }: { slug: string; csrf: string; initial: Settings; alone: boolean }) {
  const act = useAct();
  const [s, setSettings] = useState(initial);
  const [saved, setSaved] = useState(false);
  const set = (change: Partial<Settings>) => {
    setSettings((now) => ({ ...now, ...change }));
    setSaved(false);
  };
  const number = (key: "second_look_hours" | "second_look_one_in" | "appeal_days", label: string, min: number, max: number) => (
    <label className="hc-label">{label}<input className="hc-input rv-num" type="number" required min={min} max={max} value={s[key]} onChange={(e) => set({ [key]: Number(e.target.value) })} /></label>
  );
  return (
    <form className="rv-column rv-narrow" onSubmit={(e) => {
      e.preventDefault();
      act.run(() => saveSettings(slug, { csrf, ...settingsForm(s), name: s.name.trim(), about: s.about.trim() }), () => setSaved(true));
    }}>
      <Card className="flex flex-col gap-3">
        <h2 className="hc-heading">Program</h2>
        <label className="hc-label">Name<input className="hc-input" required maxLength={80} value={s.name} onChange={(e) => set({ name: e.target.value })} /></label>
        <label className="hc-label">About<textarea className="hc-textarea" rows={3} maxLength={1000} value={s.about} onChange={(e) => set({ about: e.target.value })} /></label>
      </Card>
      <Card className="flex flex-col gap-3">
        <h2 className="hc-heading">Reviewing</h2>
        <label className="hc-check"><input type="checkbox" checked={s.second_look} onChange={(e) => set({ second_look: e.target.checked })} />A second reviewer confirms some decisions</label>
        {s.second_look && (
          <>
            <div className="rv-row">
              {number("second_look_hours", "Every approval from, hours", 1, 10000)}
              {number("second_look_one_in", "One in this many others", 0, 1000)}
            </div>
            <p className="hc-muted text-sm">Every "not accepted" is confirmed too. 0 picks none of the others.</p>
            {alone && <Callout tone="warning">{NOBODY_CONFIRMS}</Callout>}
          </>
        )}
        <div className="rv-row">{number("appeal_days", "Days to appeal", 0, 365)}</div>
      </Card>
      <Card>
        <h2 className="hc-heading">Checks</h2>
        <p className="hc-muted mb-3 text-sm">A check only informs. A person decides.</p>
        <ul className="rv-list">
          {s.checks.map((c) => (
            <li key={c.id}>
              <label className="hc-check">
                <input type="checkbox" checked={c.on} onChange={(e) => set({ checks: s.checks.map((o) => (o.id === c.id ? { ...o, on: e.target.checked } : o)) })} />
                <span><strong>{c.title}</strong><span className="rv-sub">{c.explanation}</span></span>
              </label>
              <Badge tone={c.level === "notice" ? "warning" : "neutral"}>{c.level === "notice" ? "Flag" : "Info"}</Badge>
            </li>
          ))}
        </ul>
      </Card>
      <Problem problem={act.problem} clear={act.clear} />
      <div className="rv-actions">
        <Button type="submit" disabled={act.busy}>Save settings</Button>
        <span role="status" className="hc-muted text-sm">{saved ? "Saved." : ""}</span>
      </div>
    </form>
  );
}
