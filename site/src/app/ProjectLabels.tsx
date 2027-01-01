// A project's tags: shown, edited, and counted time added up by tag.
import { useState, type FormEvent } from "react";
import { useLoad } from "./api";
import { duration } from "./format";
import { change, said } from "./own";
import { parseTags, type TagTotals } from "./project-labels";
import { sampleTagTotals } from "./sample";
import { Button } from "./ui/Button";
import { SeriesList } from "./ui/calm";
import { Widget } from "./ui/Widget";

export function Tags({ tags }: { tags?: string[] }) {
  return tags?.length ? <ul className="label-tags" aria-label="Tags">{tags.map((t) => <li key={t}>{t}</li>)}</ul> : null;
}

/** The project's tags with one small field to change them. */
export function TagEditor({ name, tags, csrf, onSaved }: { name: string; tags: string[]; csrf: string; onSaved: (tags: string[]) => void }) {
  const [text, setText] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function save(event: FormEvent) {
    event.preventDefault();
    if (busy || text === undefined) return;
    setBusy(true);
    setError("");
    try {
      onSaved((await change<{ tags: string[] }>("/api/app/projects/labels", { name, tags: parseTags(text), csrf })).tags);
      setText(undefined);
    } catch (problem) {
      setError(said(problem));
    }
    setBusy(false);
  }

  if (text === undefined) {
    return (
      <div className="flex flex-wrap items-center gap-2">
        <Tags tags={tags} />
        <Button size="sm" variant="ghost" onClick={() => { setText(tags.join(", ")); setError(""); }}>{tags.length ? "Edit tags" : "Add tags"}</Button>
      </div>
    );
  }
  return (
    <form className="flex flex-wrap items-center gap-2" onSubmit={save}>
      <input className="min-h-9 w-[240px] max-w-full rounded-[10px] border border-line bg-card px-3 text-ink" aria-label="Tags, separated by commas"
        value={text} autoFocus onChange={(e) => setText(e.target.value)} placeholder="game, school" />
      <Button size="sm" variant="primary" type="submit" disabled={busy}>{busy ? "Saving…" : "Save"}</Button>
      <Button size="sm" disabled={busy} onClick={() => setText(undefined)}>Cancel</Button>
      <p className="ui-caption w-full">Tags group your projects. Separate up to 5 with commas.</p>
      {error && <p className="ui-caption w-full" role="alert">{error}</p>}
    </form>
  );
}

/** Counted time by tag over the dates the page shows. Nothing is drawn until some project has a tag. The server takes
    at most 366 days. */
export function TimeByTag({ dates }: { dates: string[] }) {
  const [from, to] = [dates[0] ?? "", dates[dates.length - 1] ?? ""];
  const load = useLoad<TagTotals>(`/api/app/projects/tags?from=${from}&to=${to}`, () => sampleTagTotals(from, to), dates.length <= 366 && from !== "");
  const data = dates.length <= 366 && load.state === "ready" ? load.data : undefined;
  if (!data?.tags.length) return null;
  return (
    <Widget title="Time by tag" meta="All counted time in these dates. A project with two tags counts under both.">
      <SeriesList rows={data.tags.map((t) => ({ key: t.tag, label: t.tag, value: t.counted_s, note: t.projects.join(", ") }))} empty="" />
      <p className="ui-caption mt-2">{duration(data.untagged_s)} of {duration(data.total_s)} has no tag.</p>
    </Widget>
  );
}
