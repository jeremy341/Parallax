// Markup only, rendered at build time. landing/dither.ts draws the big mark and landing/install.ts runs the command box.
import type { ReactNode } from "react";
import Logo from "../Logo";
import { REPO } from "../ui";
import DitherEdge from "./Dither";
import Install from "./Install";

export default function Hero({ githubIcon }: { githubIcon: ReactNode }) {
  return (
    <header className="hero" data-hero>
      <div className="hero-wrap hero-top relative z-[2] flex items-center justify-between gap-3">
        <a className="hero-brand" href="/">
          <Logo className="hero-logo" />
          <span>Parallax</span>
        </a>
        <nav aria-label="Main" className="flex items-center gap-1">
          <a className="hero-link" href="/docs/">Docs</a>
          <a className="hero-link hero-icon" href={REPO} aria-label="Parallax on GitHub">
            {githubIcon}
          </a>
          <a className="hero-signin" href="/auth/login?next=%2Fapp%2F">Sign in</a>
        </nav>
      </div>

      <div className="hero-wrap hero-body relative z-[2]">
        <h1 className="hero-title">
          <span className="block">Two views.</span>
          <span className="block">One honest hour.</span>
        </h1>
        <p className="hero-sub">A passive time tracker for building with AI agents. Your time and your agent’s, side by side, never added.</p>

        <Install group="os" />
        <p className="hero-guide">
          <a href="/docs/install/">Install guide</a>
        </p>
      </div>

      <canvas className="hero-field" aria-hidden="true" />
      {/* Holds the mark's place. The flat logo shows until the script has drawn the dithered one on the canvas. */}
      <div className="hero-mark" data-mark aria-hidden="true">
        <svg viewBox="2 12 60 40">
          <rect x="6" y="16" width="12" height="13" fill="var(--hero-ink)" />
          <rect x="20" y="16" width="24" height="13" fill="var(--hero-paper)" />
          <rect x="20" y="35" width="24" height="13" fill="var(--hero-paper)" />
          <rect x="46" y="35" width="12" height="13" fill="var(--hero-ink)" fillOpacity=".35" />
        </svg>
      </div>

      <DitherEdge id="hero-dither" color="var(--canvas)" className="hero-edge" />
      <a className="hero-more" href="#how">How it works <span aria-hidden="true">↓</span></a>
    </header>
  );
}
