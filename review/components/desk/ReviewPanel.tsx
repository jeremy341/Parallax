"use client";

// The Review tab: what stands in the way first, then the form that fits this submission and this viewer.
import Link from "next/link";
import { useRef, useState } from "react";
import { claim, unhold } from "@/lib/actions/review";
import { aloneLine, closedWhy } from "@/lib/desk/rules";
import { clock } from "@/lib/desk/time";
import { date, who } from "@/lib/format";
import { programHref, submissionHref } from "@/lib/nav";
import type { ListQuery, Show } from "@/lib/types";
import { Confirm } from "../Confirm";
import { Button, Callout } from "../ui";
import { BanPass, Proposal } from "./BanPass";
import { DecisionView } from "./Decision";
import { useDesk } from "./DeskState";
import { FraudScores, ScoreForm } from "./FraudBox";
import { Words } from "./parts";
import { ReviewForm } from "./ReviewForm";
import { FirstPass, SecondPass } from "./SecondPass";
import { Problem, useAct } from "../useAct";

function Start({ preview }: { preview: boolean }) {
  const { w, desk, unread } = useDesk();
  const act = useAct();
  const holder = w.claim?.by ? who(w.claim.by, desk.names) : "Someone";
  const take = () => act.run(() => claim(w.program.slug, w.id, { csrf: desk.csrf, ...(preview ? { take_over: true } : {}) }));
  return (
    <div className="dk-card">
      <h3 className="hc-heading">{preview ? "Preview" : w.can.second ? "Second look" : w.appeal ? "Appeal" : "First pass"}</h3>
      <p className="hc-muted text-sm">
        {preview
          ? `${holder} is reviewing this until about ${clock(w.claim!.until_ms, "UTC")} UTC. You can look around.`
          : "Looking does not hold it. Start when you are ready and it is kept for you for 30 minutes, longer while you work."}
      </p>
      <Problem problem={act.problem} clear={act.clear} />
      <div>
        {preview
          ? <Confirm label="Take over" small={false} title="Take it over?" ask={`${holder} is reviewing this. The history will say you took it over.`} disabled={act.busy || unread} onYes={take} />
          : <Button disabled={act.busy || unread} onClick={take}>Start review</Button>}
      </div>
    </div>
  );
}

function Held() {
  const { w, desk } = useDesk();
  const act = useAct();
  return (
    <div className="dk-card" data-tone="warning">
      <h3 className="hc-heading">On hold</h3>
      <p className="hc-muted text-sm">
        {w.hold!.by ? `By ${who(w.hold!.by, desk.names)}, ` : ""}{date(w.hold!.at_ms)}. Nothing can be decided until it is released. The reason is with the evidence.
      </p>
      <Problem problem={act.problem} clear={act.clear} />
      {w.can.unhold && (
        <div><Button variant="outline" disabled={act.busy} onClick={() => act.run(() => unhold(w.program.slug, w.id, { csrf: desk.csrf }))}>Release hold</Button></div>
      )}
    </div>
  );
}

function Closed() {
  const { w, desk } = useDesk();
  return (
    <>
      <Callout>{closedWhy(w, desk.you)}</Callout>
      {w.decision && (
        <div className="dk-card">
          <h3 className="hc-heading">Decision</h3>
          <DecisionView names={desk.names} decision={w.decision} claimed={w.claimed_secs} timezone={w.person.timezone} />
        </div>
      )}
    </>
  );
}

export function ReviewPanel({ show, narrow }: { show: Show; narrow: ListQuery }) {
  const { w, desk, mode, unread } = useDesk();
  const [sent, setSent] = useState("");
  // Once decided it leaves its list, so the neighbour is remembered from before.
  const next = useRef<number | null>(null);
  if (w.around) next.current = w.around.next;
  const scoring = w.can.fraud_score && w.username !== desk.you.username;
  const lone = aloneLine(w);
  return (
    <div className="flex flex-col gap-4">
      {sent && (
        <Callout tone="success">
          <span role="status">{sent}</span>{" "}
          {next.current ? <Link className="hc-link" href={submissionHref(w.program.slug, next.current, show, narrow)} prefetch={false}>Open the next one</Link>
            : <Link className="hc-link" href={programHref(w.program.slug)}>Back to the queue</Link>}
        </Callout>
      )}
      {lone && <Callout>{lone}</Callout>}
      {unread && (
        <Callout tone="warning">
          Read the <Link className="hc-link" href={programHref(w.program.slug, "guidelines")}>guidelines</Link> before you review.
        </Callout>
      )}
      {mode === "held" && <Held />}
      {mode === "ban" && <Proposal />}
      {w.appeal && mode !== "closed" && (
        <div className="dk-card" data-tone="warning">
          <h3 className="hc-heading">Answering an appeal</h3>
          <p className="hc-muted text-sm">Their words are with the evidence. Your answer is final and needs no second look.</p>
          {w.decision && <details><summary>The decision before</summary><DecisionView names={desk.names} decision={w.decision} claimed={w.claimed_secs} timezone={w.person.timezone} /></details>}
        </div>
      )}
      {(mode === "second" || (w.held && mode !== "ban")) && <FirstPass />}
      <FraudScores />

      {(mode === "start" || mode === "preview") && <Start preview={mode === "preview"} />}
      {(mode === "decide" || mode === "appeal") && <ReviewForm onSent={setSent} />}
      {mode === "second" && <SecondPass onSent={setSent} />}
      {mode === "ban" && <BanPass onSent={setSent} />}
      {/* Until the guidelines are read, the server allows nothing; the callout above says why. */}
      {mode === "closed" && !sent && !(unread && !w.decision) && <Closed />}
      {mode === "closed" && sent && w.decision && (
        <div className="dk-card"><DecisionView names={desk.names} decision={w.decision} claimed={w.claimed_secs} timezone={w.person.timezone} /></div>
      )}
      {scoring && (desk.you.role === "fraud" || w.fraud?.asked ? <ScoreForm /> : <details className="dk-score"><summary>Give a fraud score</summary><ScoreForm /></details>)}
    </div>
  );
}
