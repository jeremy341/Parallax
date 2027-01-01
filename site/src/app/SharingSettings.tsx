// Settings, "What others see": the switches for the public profile, its links, and what a visitor gets.
import { useEffect, useState, type FormEvent } from "react";
import { change, said, useOwn } from "./own";
import { sampleSharing } from "./settings-sample";
import { linksToSave, othersSee, type Sharing } from "./sharing";
import { Button } from "./ui/Button";

const SWITCHES = [
  ["projects", "Projects", "Project names and the time on each."],
  ["languages", "Languages", "Which languages you used, and how long."],
  ["activity", "Last 30 days", "A chart of each day. Programs and Hackatime-style tools can still ask for one day's total."],
  ["streak", "Days in a row", "Your streak, here and on the leaderboard."],
] as const;

const MAX_LINKS = 5;

export function SharingSettings({ csrf, username, isPublic }: { csrf: string; username: string; isPublic: boolean }) {
  const { data, failed } = useOwn<Sharing>("/api/app/sharing", sampleSharing);
  const [shown, setShown] = useState<Sharing | null>(null);
  const [links, setLinks] = useState<string[]>([""]);
  const [note, setNote] = useState("");

  const take = (next: Sharing) => {
    setShown(next);
    setLinks(next.links.length ? next.links.map((l) => l.url) : [""]);
  };
  useEffect(() => { if (data) take(data); }, [data]);

  async function send(body: Partial<Sharing>) {
    setNote("");
    try {
      take(await change<Sharing>("/api/app/sharing", { ...body, csrf }));
      setNote("Saved.");
    } catch (error) {
      setNote(said(error));
    }
  }

  if (failed) return <p className="ui-caption" role="alert">Couldn't load what your profile shows.</p>;
  if (!shown) return <p className="ui-caption">Loading…</p>;

  const save = (event: FormEvent) => {
    event.preventDefault();
    void send({ links: linksToSave(links, shown.links) });
  };

  return (
    <div className="grid gap-3">
      <p>
        {isPublic ? <>Anyone can open <a className="ui-link" href={`/@${encodeURIComponent(username)}`}>your profile</a>. They see {othersSee(shown).join(", ")}.</>
          : "Your profile is private, so nobody sees any of it. You can make it public under Profile."}
      </p>
      <div className="settings-row-group">
        {SWITCHES.map(([key, label, description]) => (
          <label key={key} className="settings-row settings-switch-row">
            <span className="settings-row-copy">
              <span className="settings-row-label">{label}</span>
              <span className="ui-caption">{description}</span>
            </span>
            <span className="settings-switch-hit">
              <input className="settings-switch-control" type="checkbox" role="switch" checked={shown[key]} onChange={(e) => void send({ [key]: e.target.checked })} />
            </span>
          </label>
        ))}
      </div>
      <form className="grid gap-2" onSubmit={save} aria-label="Links on your profile">
        <h3 className="ui-label">Links on your profile</h3>
        {links.map((value, i) => (
          <input key={i} className="ui-control w-full max-w-[420px]" type="text" inputMode="url" aria-label={`Link ${i + 1}`} placeholder="https://your-site.com"
            value={value} maxLength={200} onChange={(e) => setLinks(links.map((l, j) => (j === i ? e.target.value : l)))} />
        ))}
        <div className="flex flex-wrap gap-2">
          <Button type="submit" variant="primary">Save links</Button>
          {links.length < MAX_LINKS && <Button onClick={() => setLinks([...links, ""])}>Add another</Button>}
        </div>
      </form>
      <p className="ui-caption" role="status">{note}</p>
    </div>
  );
}
