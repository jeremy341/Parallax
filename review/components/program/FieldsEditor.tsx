"use client";

// The questions on the review form: add, order, archive, then save the list.
import { useState } from "react";
import { saveFields } from "@/lib/actions/program-settings";
import { blankField, cleanFields, fieldsProblem, KIND_LABEL, MOST_FIELDS, move, parseOptions } from "@/lib/fields";
import type { Field } from "@/lib/types";
import { Confirm } from "../Confirm";
import { Button, Callout, Card, EmptyState, Glyph } from "../ui";
import { Problem, useAct } from "../useAct";

type Row = Field & { key: number };
let keys = 0;
const rows = (fields: Field[]): Row[] => fields.filter((f) => !f.archived).map((f) => ({ ...f, key: ++keys }));

export function FieldsEditor({ slug, csrf, fields }: { slug: string; csrf: string; fields: Field[] }) {
  const act = useAct();
  const [list, setList] = useState(() => rows(fields));
  const [source, setSource] = useState(fields);
  const [changed, setChanged] = useState(false);
  const [said, setSaid] = useState("");
  // After a save the server's list comes back, with ids for the new ones.
  if (source !== fields) {
    setSource(fields);
    setList(rows(fields));
  }
  const update = (next: Row[]) => {
    setList(next);
    setChanged(true);
    setSaid("");
  };
  const set = (key: number, change: Partial<Field>) => update(list.map((f) => (f.key === key ? { ...f, ...change } : f)));
  const problem = fieldsProblem(list);
  const archived = fields.filter((f) => f.archived);
  return (
    <form className="rv-column rv-narrow" onSubmit={(e) => {
      e.preventDefault();
      if (problem) return;
      act.run(() => saveFields(slug, { csrf, fields: cleanFields(list).map(({ ...f }) => { delete (f as Partial<Row>).key; return f; }) }), () => { setChanged(false); setSaid("Saved."); });
    }}>
      <p className="hc-muted">Questions a reviewer answers with a decision. Only your team reads the answers. Up to {MOST_FIELDS}.</p>
      {list.length === 0 && <Card><EmptyState title="No questions">The review form asks only for hours and a message.</EmptyState></Card>}
      {list.map((f, i) => {
        const name = f.label || `question ${i + 1}`;
        return (
          <Card key={f.key} className="flex flex-col gap-3">
            <div className="rv-row">
              <label className="hc-label rv-grow">Question {i + 1}<input className="hc-input" maxLength={100} value={f.label} onChange={(e) => set(f.key, { label: e.target.value })} /></label>
              <label className="hc-label">Type
                <select className="hc-select" value={f.kind} onChange={(e) => set(f.key, { kind: e.target.value as Field["kind"] })}>
                  {Object.entries(KIND_LABEL).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                </select>
              </label>
            </div>
            <label className="hc-label">Help text, optional<input className="hc-input" maxLength={300} value={f.help} onChange={(e) => set(f.key, { help: e.target.value })} /></label>
            {f.kind === "select" && (
              <label className="hc-label">Options, one a line<textarea className="hc-textarea" rows={4} value={f.options.join("\n")} onChange={(e) => set(f.key, { options: e.target.value.split("\n") })} onBlur={() => set(f.key, { options: parseOptions(f.options.join("\n")) })} /></label>
            )}
            <div className="rv-actions">
              <label className="hc-check mr-auto"><input type="checkbox" checked={f.required} onChange={(e) => set(f.key, { required: e.target.checked })} />Needed to approve</label>
              <Button small variant="ghost" className="hc-btn-icon" aria-label={`Move ${name} up`} disabled={i === 0} onClick={() => update(move(list, i, -1))}><Glyph name="up-caret" size={18} /></Button>
              <Button small variant="ghost" className="hc-btn-icon" aria-label={`Move ${name} down`} disabled={i === list.length - 1} onClick={() => update(move(list, i, 1))}><Glyph name="down-caret" size={18} /></Button>
              {f.id
                ? <Confirm label="Archive" name={`Archive ${name}`} title="Archive this question?" ask="It is no longer asked. Old decisions keep their answers. Save to apply." onYes={() => update(list.filter((x) => x.key !== f.key))} />
                : <Button small variant="outline" onClick={() => update(list.filter((x) => x.key !== f.key))}>Remove</Button>}
            </div>
          </Card>
        );
      })}
      {changed && problem && <Callout tone="warning">{problem}</Callout>}
      <Problem problem={act.problem} clear={act.clear} />
      <div className="rv-actions">
        <Button variant="outline" disabled={list.length >= MOST_FIELDS} onClick={() => update([...list, { ...blankField(), key: ++keys }])}>Add a question</Button>
        <Button type="submit" disabled={act.busy || !changed || !!problem}>Save questions</Button>
        <span role="status" className="hc-muted text-sm">{said || (changed ? "Not saved yet." : "")}</span>
      </div>
      {archived.length > 0 && <p className="hc-muted text-sm">Archived: {archived.map((f) => f.label).join(", ")}.</p>}
    </form>
  );
}
