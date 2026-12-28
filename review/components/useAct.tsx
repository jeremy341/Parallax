"use client";

// Runs a change and keeps what went wrong, in plain words.
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";
import type { Result } from "@/lib/actions/run";
import { errorText } from "@/lib/desk/rules";
import { programHref } from "@/lib/nav";
import { Button, Callout } from "./ui";

type Problem = { code: string | null; text: string };

export function useAct() {
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, start] = useTransition();
  const run = <T,>(change: () => Promise<Result<T>>, done?: (data: T) => void) =>
    start(async () => {
      setProblem(null);
      try {
        const result = await change();
        if (result.ok) done?.(result.data);
        else setProblem({ code: result.code, text: errorText(result.code, result.error) });
      } catch {
        setProblem({ code: null, text: "That did not go through. Check your connection and try again." });
      }
    });
  return { run, busy, problem, clear: () => setProblem(null) };
}

export function Problem({ problem, clear }: { problem: Problem | null; clear: () => void }) {
  const router = useRouter();
  const { program } = useParams<{ program: string }>();
  // The decision panel's pinned bar would cover a message that lands below the fold.
  const show = useCallback((node: HTMLDivElement | null) => node?.scrollIntoView({ block: "center" }), []);
  if (!problem) return null;
  return (
    <div ref={show}>
      <Callout tone="danger">
        <span>{problem.text}</span>{" "}
        {problem.code === "guidelines" && <Link className="hc-link" href={programHref(program, "guidelines")}>Open the guidelines</Link>}
        {problem.code === "changed" && (
          <Button small variant="outline" onClick={() => { clear(); router.refresh(); }}>Reload</Button>
        )}
      </Callout>
    </div>
  );
}
