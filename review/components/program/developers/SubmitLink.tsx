"use client";

// The submit link: the program's own form sends people to Parallax, and they come back to it with their hours.
import { useState } from "react";
import { saveSubmitForm } from "@/lib/actions/developers";
import { formProblem, FORM_NAMES } from "@/lib/developers";
import type { Developers } from "@/lib/types";
import { CopyButton } from "../../Copy";
import { Button, Callout, Card } from "../../ui";
import { Problem, useAct } from "../../useAct";

const EXAMPLE = "https://forms.example.com/yours?prefill_Hours={hours}&prefill_Review={review_url}";

export function SubmitLink({ slug, csrf, data }: { slug: string; csrf: string; data: Developers }) {
  const act = useAct();
  const [url, setUrl] = useState(data.form_url);
  const [said, setSaid] = useState("");
  const problem = formProblem(url.trim());
  return (
    <Card className="flex flex-col gap-3">
      <h2 className="hc-heading">Submit link</h2>
      <p className="hc-muted text-sm">The quickest way in, with no code: link to it from your form. People sign in, pick their project and land back on your form with their hours and a review page filled in.</p>
      <form className="rv-form" onSubmit={(e) => {
        e.preventDefault();
        if (!problem) act.run(() => saveSubmitForm(slug, { csrf, url: url.trim() }), ({ form_url }) => {
          setUrl(form_url);
          setSaid(form_url ? "Saved. The link is on." : "Saved. The link is off.");
        });
      }}>
        <label className="hc-label">
          Your form&apos;s address
          <input className="hc-input hc-mono" type="url" spellCheck={false} maxLength={2000} placeholder={EXAMPLE} value={url} onChange={(e) => { setUrl(e.target.value); setSaid(""); }} />
          <span className="hc-muted text-xs font-normal">After the ?, these are filled in: {FORM_NAMES.map((n) => `{${n}}`).join(" ")}. Leave empty to turn the link off.</span>
        </label>
        {problem && <Callout tone="warning">{problem}</Callout>}
        <Problem problem={act.problem} clear={act.clear} />
        <div className="rv-actions">
          <Button type="submit" disabled={act.busy || !!problem}>Save form</Button>
          <span role="status" className="hc-muted text-sm">{said}</span>
        </div>
      </form>
      {data.form_url && (
        <div className="flex flex-col gap-2">
          <span className="hc-muted">Your submit link</span>
          <code className="rv-code">{data.submit_url}</code>
          <div className="rv-actions"><CopyButton value={data.submit_url} /><span className="hc-muted text-sm">Add <code>?from=2026-12-01</code> to start the dates there.</span></div>
          <p className="hc-muted text-sm">A person can edit what is filled into a form. Trust the review page, not the hours in your sheet.</p>
        </div>
      )}
    </Card>
  );
}
