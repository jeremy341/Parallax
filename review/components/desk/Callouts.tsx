// What to know before reading the evidence.
import { date, who } from "@/lib/format";
import type { Workspace } from "@/lib/types";
import { Callout } from "../ui";
import { DecisionView } from "./Decision";
import { Words } from "./parts";

export function Callouts({ w, names }: { w: Workspace; names?: Record<string, string> }) {
  return (
    <>
      {!w.connected && (
        <Callout tone="danger">
          <strong>Connection closed.</strong> The participant removed this program, so times, commits, checks and pictures are closed. It can't be approved.
        </Callout>
      )}
      {w.hold && (
        <Callout tone="warning">
          <strong>On hold.</strong> <Words>{w.hold.reason}</Words>
        </Callout>
      )}
      {w.appeal && (
        <Callout tone="warning">
          <strong>Appeal, {date(w.appeal.at_ms)}</strong>
          <Words>{w.appeal.text}</Words>
        </Callout>
      )}
      {w.sent_back && (
        <Callout tone="warning">
          <strong>Sent back after a second look</strong>
          <span className="hc-muted text-sm"> {w.sent_back.by ? `by ${who(w.sent_back.by, names)}, ` : ""}{date(w.sent_back.at_ms)}</span>
          {w.sent_back.note && <Words>{w.sent_back.note}</Words>}
        </Callout>
      )}
      {w.earlier && (
        <details className="dk-fold">
          <summary>Round {w.earlier.round}: what was decided</summary>
          <DecisionView names={names} decision={w.earlier} claimed={w.claimed_secs} timezone={w.person.timezone} />
        </details>
      )}
    </>
  );
}
