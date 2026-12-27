// Who reviews a program, and whether it takes submissions. Admins only; the server checks that again.
import { useState, type FormEvent } from "react";
import { useMe } from "../api";
import { Button } from "../ui/Button";
import { problem, useGet, write } from "../submit/api";
import type { ReviewProgram } from "../submit/types";
import "../submit/review-flow.css";

export function useReviewPrograms() {
  return useGet<{ programs: ReviewProgram[] }>("/api/app/review/programs");
}

export function ReviewSettings({ program, reload }: { program: ReviewProgram; reload: () => void }) {
  const account = useMe();
  const csrf = account.state === "ready" ? account.data.csrf : "";
  const [open, setOpen] = useState(program.open);
  const [second, setSecond] = useState(program.second_look);
  const [about, setAbout] = useState(program.about);
  const [username, setUsername] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const path = `/api/app/review/programs/${encodeURIComponent(program.slug)}`;

  async function send(url: string, body: object, done: string) {
    setBusy(true);
    setError("");
    setSaved("");
    try {
      await write(url, csrf, body);
      setSaved(done);
      reload();
    } catch (failed) {
      setError(problem(failed));
    }
    setBusy(false);
  }
  const save = (event: FormEvent) => {
    event.preventDefault();
    void send(path, { open, second_look: second, about: about.trim() }, "Saved.");
  };
  const add = (event: FormEvent) => {
    event.preventDefault();
    const name = username.trim().replace(/^@/, "");
    if (name) void send(`${path}/reviewers`, { username: name, add: true }, `@${name} can now review this program.`).then(() => setUsername(""));
  };

  return (
    <div className="rf-settings">
      <h4 className="rf-label">Submissions and review</h4>
      <form className="rf-stack" onSubmit={save}>
        <label className="rf-check"><input type="checkbox" checked={open} onChange={(e) => setOpen(e.target.checked)} />Open for submissions</label>
        <label className="rf-check"><input type="checkbox" checked={second} onChange={(e) => setSecond(e.target.checked)} />A second reviewer confirms some decisions</label>
        <label className="rf-field">About, shown to participants<textarea className="rf-input" rows={2} maxLength={1000} value={about} onChange={(e) => setAbout(e.target.value)} /></label>
        <p><Button type="submit" disabled={busy || !csrf}>Save</Button></p>
      </form>
      <div className="rf-stack">
        <p className="rf-label">Reviewers of this program</p>
        {program.reviewers.length ? (
          <ul className="rf-plain">
            {program.reviewers.map((r) => {
              const name = typeof r === "string" ? r : r.username;
              return <li key={name}><span>@{name}</span><Button variant="ghost" disabled={busy || !csrf} aria-label={`Remove @${name}`} onClick={() => void send(`${path}/reviewers`, { username: name, add: false }, `@${name} removed.`)}>Remove</Button></li>;
            })}
          </ul>
        ) : <p className="ui-caption">None yet. Staff can review every program.</p>}
        <form className="rf-add" onSubmit={add}>
          <label className="rf-field">Username<input className="rf-input" value={username} maxLength={64} autoComplete="off" onChange={(e) => setUsername(e.target.value)} /></label>
          <Button type="submit" disabled={busy || !csrf || !username.trim()}>Add</Button>
        </form>
      </div>
      <p role="status" className="ui-caption">{saved}</p>
      {error && <p className="rf-problem" role="alert">{error}</p>}
    </div>
  );
}
