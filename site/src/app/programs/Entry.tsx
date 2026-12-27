// What somebody sees before there is a queue: signed out, an invite, or no program yet.
import { useState, type FormEvent } from "react";
import Logo from "../../components/Logo";
import { Button, buttonClass } from "../ui/Button";
import { useGet, write } from "./api";
import { routeHref, slugify, SLUG_PATTERN } from "./logic";
import { AppLink, go, Problem } from "./parts";
import { date, localZone } from "./time";
import type { Home, Invite } from "./types";
import { useAction } from "./useAction";

export function SignedOut({ invite }: { invite: boolean }) {
  const next = typeof window === "undefined" ? "/programs/" : window.location.pathname + window.location.search;
  return (
    <main id="what" className="pr-entry">
      <Logo className="h-8 w-[52px]" />
      <h1 className="ui-page-title">Parallax Review</h1>
      <p>{invite ? "Sign in to open your invite." : "Where a program's reviewers check submissions against the time Parallax recorded."}</p>
      <a className={buttonClass("primary", "lg")} href={`/auth/login?next=${encodeURIComponent(next)}`}>Sign in with Hack Club</a>
      <a className="ui-link" href="/docs/programs/">Developer docs</a>
    </main>
  );
}

export function InviteScreen({ code, csrf, location, refresh }: { code: string; csrf: string; location: string; refresh: () => Promise<void> }) {
  const path = `/api/programs/invites/${encodeURIComponent(code)}`;
  const [load] = useGet<Invite>(path);
  const { busy, error, run } = useAction();
  const join = () => void run(async () => {
    const { slug } = await write<{ slug: string }>(path, csrf);
    await refresh();
    go(routeHref(location, { program: slug }));
  });
  if (load.state === "loading") return <p className="pr-entry text-dim" role="status">Loading the invite</p>;
  if (load.state !== "ready") {
    return (
      <div className="pr-entry">
        <h1 className="ui-page-title">This invite does not work</h1>
        <p>{load.state === "error" ? load.message : "It was used, has run out or does not exist. Ask a lead for a new one."}</p>
        <AppLink className={buttonClass()} location={location} to={{}}>Back</AppLink>
      </div>
    );
  }
  const { program, role, member, expires_ms } = load.data;
  return (
    <div className="pr-entry">
      <h1 className="ui-page-title">{program.name}</h1>
      {member ? <>
        <p>You are already a member of this program.</p>
        <AppLink className={buttonClass("primary", "lg")} location={location} to={{ program: program.slug }}>Open it</AppLink>
      </> : <>
        <p>You are invited as a <strong>{role}</strong>.</p>
        <Button variant="primary" size="lg" disabled={busy} onClick={join}>Join</Button>
        <p className="ui-caption">The invite works once, until {date(expires_ms, localZone)}.</p>
      </>}
      <Problem>{error}</Problem>
    </div>
  );
}

export function MakeProgram({ home, location, refresh }: { home: Home; location: string; refresh: () => Promise<void> }) {
  const [name, setName] = useState("");
  const [typed, setTyped] = useState<string | null>(null);
  const slug = typed ?? slugify(name);
  const { busy, error, run } = useAction();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(async () => {
      const made = await write<{ slug: string }>("/api/programs", home.csrf, { slug, name: name.trim() });
      await refresh();
      go(routeHref(location, { program: made.slug, view: "developers" }));
    });
  };
  return (
    <div className="pr-narrow">
      <section className="ui-widget" aria-labelledby="make-title">
        <h1 id="make-title" className="ui-widget-title">{home.programs.length ? "Make a program" : "You have no program yet"}</h1>
        {home.can_create ? (
          <form className="rf-stack" onSubmit={submit}>
            <label className="rf-field">Name<input className="rf-input" name="name" required maxLength={80} value={name} onChange={(e) => setName(e.target.value)} /></label>
            <label className="rf-field">Slug
              <input className="rf-input ui-mono" name="slug" required minLength={2} maxLength={40} pattern={SLUG_PATTERN} autoComplete="off" spellCheck={false} aria-describedby="slug-hint" value={slug} onChange={(e) => setTyped(e.target.value)} />
            </label>
            <p id="slug-hint" className="ui-caption">Small letters, numbers and hyphens. It is your client id and cannot be changed.</p>
            <p><Button type="submit" variant="primary" disabled={busy}>Make a program</Button></p>
            <Problem>{error}</Problem>
          </form>
        ) : <p className="text-dim">This account cannot make another program.</p>}
      </section>
      <p className="ui-caption">Were you invited? Open the link you were sent.</p>
    </div>
  );
}
