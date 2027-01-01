// Colour, description and tags of a project: shown, edited, and added up by tag.
import { useId, useState, type FormEvent } from "react";
import { useLoad } from "./api";
import { duration } from "./format";
import { change, said, useOwn } from "./own";
import { LABEL_COLOURS, labelColour, parseTags, type Labels, type TagTotals } from "./project-labels";
import { sampleTagTotals } from "./sample";
import { Button } from "./ui/Button";
import { SeriesList } from "./ui/calm";
import { Widget } from "./ui/Widget";

/** The colour as a dot, with its name for those who don't see it. The project's name always stands beside it. */
export function Dot({ color }: { color?: string }) {
  const value = labelColour(color);
  return value ? <><i aria-hidden="true" className="label-dot" style={{ background: value }} /><span className="sr-only">{color} </span></> : null;
}

export function Tags({ tags }: { tags?: string[] }) {
  return tags?.length ? <ul className="label-tags" aria-label="Tags">{tags.map((t) => <li key={t}>{t}</li>)}</ul> : null;
}

export function LabelsEditor({ name, labels, csrf, onSaved, onClose }: {
  name: string; labels: Labels; csrf: string; onSaved: (labels: Labels) => void; onClose: () => void;
}) {
  const [color, setColor] = useState(labels.color ?? "");
  const [description, setDescription] = useState(labels.description ?? "");
  const [tags, setTags] = useState((labels.tags ?? []).join(", "));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const list = useId();
  const used = useOwn<{ used: string[] }>("/api/app/projects/tags", () => ({ used: ["game", "hardware", "rust", "web"] })).data?.used ?? [];

  async function save(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      onSaved(await change<Labels>("/api/app/projects/labels", { name, color, description: description.trim(), tags: parseTags(tags), csrf }));
    } catch (problem) {
      setError(said(problem));
      setBusy(false);
    }
  }

  return (
    <form className="grid w-full max-w-[560px] gap-3 rounded-(--r-card) bg-card p-3" onSubmit={save} aria-label={`Colour, description and tags of ${name}`}>
      <fieldset className="min-w-0 border-0 p-0">
        <legend className="ui-label mb-1.5">Colour</legend>
        <div className="flex flex-wrap gap-1.5">
          {["", ...LABEL_COLOURS].map((c) => (
            <label key={c || "none"} className="label-choice">
              <input type="radio" name="color" value={c} checked={color === c} onChange={() => setColor(c)} />
              {c && <i aria-hidden="true" className="label-dot" style={{ background: labelColour(c) }} />}
              {c || "None"}
            </label>
          ))}
        </div>
      </fieldset>
      <label className="ui-label grid gap-1.5">
        Description
        <input className="min-h-10 w-full rounded-[10px] border border-line bg-card-2 px-3 font-normal text-ink" value={description} maxLength={160} onChange={(e) => setDescription(e.target.value)} placeholder="One line about it" />
      </label>
      <label className="ui-label grid gap-1.5">
        Tags
        <input className="min-h-10 w-full rounded-[10px] border border-line bg-card-2 px-3 font-normal text-ink" value={tags} list={list} onChange={(e) => setTags(e.target.value)} placeholder="game, jam" />
        <span className="ui-caption font-normal">Up to 5, separated by commas.{used.length ? ` In use: ${used.join(", ")}.` : ""}</span>
      </label>
      <datalist id={list}>{used.map((t) => <option key={t} value={t} />)}</datalist>
      <p className="ui-caption">Only you see these, unless you switch on descriptions and tags for your public profile. The colour shows there too.</p>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" variant="primary" type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</Button>
        <Button size="sm" disabled={busy} onClick={onClose}>Cancel</Button>
      </div>
      {error && <p className="ui-caption" role="alert">{error}</p>}
    </form>
  );
}

/** Counted time by tag over the dates the page shows. The server takes at most 366 days. */
export function TimeByTag({ dates }: { dates: string[] }) {
  const [from, to] = [dates[0] ?? "", dates[dates.length - 1] ?? ""];
  const long = dates.length > 366;
  const load = useLoad<TagTotals>(`/api/app/projects/tags?from=${from}&to=${to}`, () => sampleTagTotals(from, to), !long && from !== "");
  const data = load.state === "ready" ? load.data : undefined;
  return (
    <Widget title="Time by tag" meta="Counted time in this range, not narrowed by the filters above. A project with two tags counts under both, so tags can add up to more than the total.">
      {long ? <p className="text-dim">Choose a year or less to see totals by tag.</p>
        : load.state === "loading" ? <div className="ui-skeleton h-16 !bg-card-2" aria-label="Loading totals by tag" aria-busy="true" />
        : !data ? <p className="ui-caption" role="alert">Couldn't load the totals by tag.</p>
        : data.tags.length === 0 ? <p className="text-dim">No tagged project has time here. Add tags on a project's page.</p>
        : <>
          <SeriesList rows={data.tags.map((t) => ({ key: t.tag, label: t.tag, value: t.counted_s, note: t.projects.join(", ") }))} empty="" />
          <p className="ui-caption mt-2">{duration(data.total_s)} counted in all, {duration(data.untagged_s)} of it without a tag.</p>
        </>}
    </Widget>
  );
}
