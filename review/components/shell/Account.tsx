// Who you are, the theme and sign out: rows at the bottom of the sidebar, or icons in the bar (`bar`).
import { demoSignOut } from "@/lib/actions/demo";
import type { Person } from "@/lib/types";
import { Glyph } from "../ui";
import { ThemeToggle } from "./ThemeToggle";

export function Account({ user, csrf, demo, bar = false }: { user: Person; csrf: string; demo: boolean; bar?: boolean }) {
  const row = bar ? "hc-btn hc-btn-ghost hc-btn-icon" : "rv-rail-link";
  const label = bar ? "sr-only" : "rv-rail-label";
  const out = (
    <button type="submit" className={row} title="Sign out">
      <Glyph name="door-leave" />
      <span className={label}>Sign out</span>
    </button>
  );
  return (
    <>
      {!bar && (
        <p className="rv-account">
          {user.name ?? user.username}
          <span>@{user.username}</span>
        </p>
      )}
      <ThemeToggle className={row} labelClass={label} />
      {demo ? (
        <form action={demoSignOut.bind(null, true)}>{out}</form>
      ) : (
        // The server's own sign-out: outside /review, with its csrf value.
        <form method="post" action="/auth/logout">
          <input type="hidden" name="csrf" value={csrf} />
          {out}
        </form>
      )}
    </>
  );
}
