"use client";

// Signing out also forgets every draft this browser holds. `data-leaves`: a waiting verdict asks before this goes.
import type { ReactNode } from "react";
import { clearDrafts } from "@/lib/desk/draft";

const forget = () => {
  try {
    clearDrafts(localStorage);
  } catch {}
};

export function SignOut({ demo, csrf, children }: { demo?: () => Promise<void>; csrf: string; children: ReactNode }) {
  if (demo) return <form action={demo} onSubmit={forget} data-leaves>{children}</form>;
  // The server's own sign-out: outside /review, with its csrf value.
  return (
    <form method="post" action="/auth/logout" onSubmit={forget} data-leaves>
      <input type="hidden" name="csrf" value={csrf} />
      {children}
    </form>
  );
}
