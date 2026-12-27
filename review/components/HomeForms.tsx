"use client";

import { useRouter } from "next/navigation";
import { useState, useTransition } from "react";
import { createProgram, join } from "@/lib/actions/program";
import { programHref } from "@/lib/nav";
import { Button, Callout } from "./ui";

function useGo() {
  const router = useRouter();
  const [error, setError] = useState("");
  const [busy, start] = useTransition();
  const go = (change: () => Promise<{ ok: true; data: { slug: string } } | { ok: false; error: string }>) =>
    start(async () => {
      const result = await change();
      if (result.ok) router.push(programHref(result.data.slug));
      else setError(result.error);
    });
  return { error, busy, go };
}

export function NewProgram({ csrf }: { csrf: string }) {
  const { error, busy, go } = useGo();
  return (
    <form className="flex flex-col gap-3" action={(form) => go(() => createProgram({ csrf, name: String(form.get("name")), slug: String(form.get("slug")) }))}>
      <label className="hc-label">Name<input className="hc-input" name="name" required maxLength={60} /></label>
      <label className="hc-label">
        Address
        <input className="hc-input" name="slug" required maxLength={40} pattern="[a-z0-9][a-z0-9\-]+" />
        <span className="hc-muted text-xs font-normal">Small letters, numbers and dashes. It is also the program's app ID.</span>
      </label>
      {error && <Callout tone="danger">{error}</Callout>}
      <Button type="submit" disabled={busy} className="self-start">Make program</Button>
    </form>
  );
}

export function JoinButton({ code, csrf }: { code: string; csrf: string }) {
  const { error, busy, go } = useGo();
  return (
    <>
      {error && <Callout tone="danger">{error}</Callout>}
      <Button disabled={busy} onClick={() => go(() => join(code, { csrf }))}>Join</Button>
    </>
  );
}
