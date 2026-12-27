"use client";

// The program's replies, which leads write, and your own.
import { saveMyReplies, saveSettings } from "@/lib/actions/program-settings";
import type { Reply, SettingsForm } from "@/lib/types";
import { Card } from "../ui";
import { RepliesEditor } from "./RepliesEditor";

export function RepliesView({ slug, csrf, team, mine, settings }: { slug: string; csrf: string; team: Reply[]; mine: Reply[]; settings: SettingsForm | null }) {
  return (
    <div className="rv-split">
      {settings ? (
        // The program's replies are part of its settings, so they are saved with the rest unchanged.
        <RepliesEditor title="The program's replies" hint="Every reviewer can use these." initial={team} save={(replies) => saveSettings(slug, { csrf, ...settings, replies })} />
      ) : (
        <Card>
          <h2 className="hc-heading">The program's replies</h2>
          <p className="hc-muted mb-3 text-sm">Your leads write these.</p>
          {team.length === 0 && <p className="text-sm">None yet.</p>}
          <ul className="rv-list">
            {team.map((r) => <li key={r.name}><div><strong>{r.name}</strong><span className="rv-sub whitespace-pre-wrap">{r.text}</span></div></li>)}
          </ul>
        </Card>
      )}
      <RepliesEditor title="Your own replies" hint="Only you see these." initial={mine} save={(replies) => saveMyReplies(slug, { csrf, replies })} />
    </div>
  );
}
