// Back to the hero's orange: the last invitation, the small print, and the name as big as the page.
// landing/sections.ts draws the name in dithered slabs; until then, and without it, it is plain type.
import { REPO, wrap } from "../ui";

export default function EndCta() {
  return (
    <footer className="end">
      <div className={wrap}>
        <div className="end-call">
          <h2>Try it on your own hour.</h2>
          <p>
            <a className="end-install" href="/docs/install/">Install guide</a>
            <a className="end-signin" href="/auth/login?next=%2Fapp%2F">Sign in</a>
          </p>
        </div>
        <div className="end-small">
          <span>AGPL-3.0. Not an official Hack Club product.</span>
          <span>
            <a href="/docs/">Docs</a>
            <a href={REPO}>GitHub</a>
            <a href="/docs/credits/">Licence</a>
          </span>
        </div>
      </div>
      <div className="end-name" data-name>
        <span aria-hidden="true">Parallax</span>
        <canvas role="img" aria-label="Parallax in blocks. Arrow keys turn the letters." tabIndex={0} />
      </div>
    </footer>
  );
}
