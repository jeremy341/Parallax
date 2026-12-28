import { demoSignOut } from "@/lib/actions/demo";
import { Mark } from "./Mark";
import { buttonClass } from "./ui";

/** `next` is a path under /review that this app built itself. */
export function SignedOut({ next = "/review" }: { next?: string }) {
  return (
    <main className="mx-auto flex min-h-[80vh] max-w-sm flex-col items-center justify-center gap-4 px-6 text-center">
      <div className="h-16 w-16"><Mark /></div>
      <h1 className="hc-title">Parallax Review</h1>
      <p className="hc-muted">Where programs review what people send them.</p>
      {process.env.REVIEW_DEMO === "1" ? (
        <form action={demoSignOut.bind(null, false)}>
          <button type="submit" className={buttonClass()}>Sign in with Hack Club</button>
        </form>
      ) : (
        // A plain link: sign-in is the server's page, outside this app.
        <a className={buttonClass()} href={`/auth/login?next=${encodeURIComponent(next)}`}>Sign in with Hack Club</a>
      )}
    </main>
  );
}
