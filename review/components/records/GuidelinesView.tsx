"use client";

// Read the guidelines and say so; leads write them, with a preview.
import { useState } from "react";
import { readGuidelines, saveGuidelines } from "@/lib/actions/program-settings";
import type { Guidelines } from "@/lib/types";
import { Markdown } from "../Markdown";
import { Button, Callout, Card, EmptyState } from "../ui";
import { Problem, useAct } from "../useAct";

const MOST = 20_000;

export function GuidelinesView({ slug, csrf, guidelines, lead, reads }: { slug: string; csrf: string; guidelines: Guidelines; lead: boolean; reads: boolean }) {
  const act = useAct();
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(guidelines.text);
  const [again, setAgain] = useState(false);
  const [saved, setSaved] = useState(false);
  const empty = !guidelines.text.trim();
  const unread = reads && !empty && guidelines.read < guidelines.version;

  if (editing) {
    return (
      <form className="rv-column" onSubmit={(e) => {
        e.preventDefault();
        act.run(() => saveGuidelines(slug, { csrf, text, read_again: again }), () => { setEditing(false); setAgain(false); setSaved(true); });
      }}>
        <div className="rv-split">
          <Card>
            <label className="hc-label">
              Guidelines, in Markdown
              <textarea className="hc-textarea" rows={18} maxLength={MOST} value={text} onChange={(e) => setText(e.target.value)} />
              <span className="hc-muted text-xs font-normal">{text.length.toLocaleString("en-US")} of 20,000 characters. Leave it empty to ask for no reading.</span>
            </label>
          </Card>
          <Card>
            <h2 className="hc-heading mb-3">Preview</h2>
            {text.trim() ? <Markdown text={text} /> : <p className="hc-muted">Nothing to show.</p>}
          </Card>
        </div>
        <label className="hc-check"><input type="checkbox" checked={again} onChange={(e) => setAgain(e.target.checked)} />Ask everyone to read it again before they review</label>
        <Problem problem={act.problem} clear={act.clear} />
        <div className="rv-actions">
          <Button type="submit" disabled={act.busy}>Save guidelines</Button>
          <Button variant="ghost" onClick={() => { setEditing(false); setText(guidelines.text); }}>Cancel</Button>
        </div>
      </form>
    );
  }
  return (
    <div className="rv-column rv-narrow">
      <div className="rv-actions">
        <span role="status" className="hc-muted text-sm">{saved ? "Saved." : ""}</span>
        {lead && <Button small variant="outline" onClick={() => { setText(guidelines.text); setEditing(true); setSaved(false); }}>Edit guidelines</Button>}
      </div>
      {unread && <Callout tone="warning">Read this before you review. Press the button at the end when you have.</Callout>}
      <Card>{empty ? <EmptyState title="No guidelines yet">{lead ? "Write what reviewers should look for." : "Your leads have not written any."}</EmptyState> : <Markdown text={guidelines.text} />}</Card>
      <Problem problem={act.problem} clear={act.clear} />
      {unread && <div><Button disabled={act.busy} onClick={() => act.run(() => readGuidelines(slug, { csrf, version: guidelines.version }))}>I have read this</Button></div>}
      {reads && !empty && !unread && <p className="hc-muted text-sm">You have read this version.</p>}
    </div>
  );
}
