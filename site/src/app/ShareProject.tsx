// One project by link: off until made here. The address shows that project and nothing else about the person.
import { useState } from "react";
import { change, said, useOwn } from "./own";
import { sampleShares } from "./sample";
import type { Share } from "./sharing";
import { Button } from "./ui/Button";
import { Widget } from "./ui/Widget";

export function ShareProject({ project, hidden, csrf }: { project: string; hidden: boolean; csrf: string }) {
  const { data, failed, reload } = useOwn<{ shares: Share[] }>("/api/app/shares", sampleShares);
  const [note, setNote] = useState("");
  const share = data?.shares.find((s) => s.project === project);

  async function send(path: string, body: object = {}) {
    setNote("");
    try {
      await change(path, { project, csrf, ...body });
      reload();
    } catch (error) {
      setNote(said(error));
    }
  }

  async function copy(url: string) {
    try {
      await navigator.clipboard.writeText(url);
      setNote("Copied.");
    } catch {
      setNote("Couldn't copy. Select the address and copy it.");
    }
  }

  return (
    <Widget title="Share this project" meta="A page for anyone you send the address to. It shows the project's name, counted time by day, languages and last active day.">
      {failed ? <p className="ui-caption" role="alert">Couldn't load the share link.</p>
        : !data ? <p className="ui-caption">Loading…</p>
        : hidden ? <p className="text-dim">This project is hidden, so it has no link. Show it first.</p>
        : share ? (
          <div className="grid justify-items-start gap-2">
            <input className="ui-control ui-mono w-full" aria-label="Share address" readOnly value={share.url} onFocus={(e) => e.currentTarget.select()} />
            <div className="flex flex-wrap gap-2">
              <Button size="sm" variant="primary" onClick={() => void copy(share.url)}>Copy</Button>
              <a className="ui-btn ui-btn-quiet ui-btn-sm" href={share.url} target="_blank" rel="noreferrer">Open</a>
              <Button size="sm" onClick={() => void send("/api/app/shares", { renew: true })}>New address</Button>
              <Button size="sm" onClick={() => void send("/api/app/shares/delete")}>Turn off</Button>
            </div>
            <p className="ui-caption">A new address stops the old one. Hiding the project stops the link too.</p>
          </div>
        ) : <Button onClick={() => void send("/api/app/shares")}>Make a link</Button>}
      {note && <p className="ui-caption mt-2" role="status">{note}</p>}
    </Widget>
  );
}
