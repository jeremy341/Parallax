"use client";

// Takes the oldest free one and opens it. Also the key "n".
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState, useTransition } from "react";
import { next } from "@/lib/actions/review";
import { submissionHref } from "@/lib/nav";
import type { Show } from "@/lib/types";
import { typing } from "../shell/CommandPalette";
import { Button } from "../ui";

export function ReviewNext({ slug, csrf, show }: { slug: string; csrf: string; show: Show }) {
  const router = useRouter();
  const [said, setSaid] = useState("");
  const [busy, start] = useTransition();
  const take = useCallback(
    () =>
      start(async () => {
        const result = await next(slug, { csrf, show });
        if (!result.ok) setSaid(result.error);
        else if (result.data.id === null) setSaid("Nothing left to take.");
        else router.push(submissionHref(slug, result.data.id, show));
      }),
    [slug, csrf, show, router],
  );
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "n" && !event.ctrlKey && !event.metaKey && !event.altKey && !typing(event.target) && !document.querySelector("dialog[open]")) take();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [take]);
  return (
    <>
      <span role="status" className="hc-muted text-sm">{said}</span>
      <Button small disabled={busy} onClick={take}>Review next</Button>
    </>
  );
}
