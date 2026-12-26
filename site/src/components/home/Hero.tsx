// Markup only, rendered at build time. landing/dither.ts draws the big mark and landing/install.ts runs the command box.
import type { ReactNode } from "react";
import Logo from "../Logo";
import { REPO } from "../ui";

// The same commands as docs/install.md.
const commands = [
  { os: "windows", name: "Windows", command: "irm https://parallax.dino.icu/install.ps1 | iex" },
  { os: "unix", name: "macOS and Linux", command: "curl -fsSL https://parallax.dino.icu/install.sh | sh" },
];

// The hero dissolves into the page through the same ordered dither the mark is drawn with.
const CELL = 6;
const ROWS = 14;
const BAYER = [
  [0, 32, 8, 40, 2, 34, 10, 42], [48, 16, 56, 24, 50, 18, 58, 26], [12, 44, 4, 36, 14, 46, 6, 38], [60, 28, 52, 20, 62, 30, 54, 22],
  [3, 35, 11, 43, 1, 33, 9, 41], [51, 19, 59, 27, 49, 17, 57, 25], [15, 47, 7, 39, 13, 45, 5, 37], [63, 31, 55, 23, 61, 29, 53, 21],
];
const edge = Array.from({ length: ROWS * 8 }, (_, i) => ({ x: i % 8, y: Math.floor(i / 8) }))
  .filter(({ x, y }) => (BAYER[y % 8][x] + 0.5) / 64 < ((y + 1) / ROWS) ** 1.5)
  .map(({ x, y }) => `M${x * CELL} ${y * CELL}h${CELL}v${CELL}h-${CELL}z`)
  .join("");

export default function Hero({ githubIcon }: { githubIcon: ReactNode }) {
  return (
    <header className="hero" data-hero>
      <div className="hero-wrap relative z-[2] flex items-center justify-between gap-3 pt-6">
        <a className="hero-brand flex items-center gap-3 text-[23px] font-bold tracking-[-.025em]" href="/">
          <Logo className="hero-logo w-10" />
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

        <div className="install relative mt-8 max-w-[520px]" data-install>
          <fieldset className="flex gap-5">
            <legend className="sr-only">Your system</legend>
            {commands.map(({ os, name }, i) => (
              <label key={os} className="install-tab">
                <input type="radio" name="os" value={os} defaultChecked={i === 0} className="sr-only" />
                {name}
              </label>
            ))}
          </fieldset>
          {commands.map(({ os, command }) => (
            <div key={os} data-os={os} className="install-box">
              <code>{command}</code>
              <button type="button" data-copy={command} aria-label={`Copy the ${os === "windows" ? "Windows" : "macOS and Linux"} install command`}>
                Copy
              </button>
            </div>
          ))}
          <p className="sr-only" role="status" data-copy-status />
        </div>
        <p className="mt-4">
          <a className="inline-block py-1.5 font-semibold underline underline-offset-[5px]" href="/docs/install/">Install guide</a>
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

      <svg className="hero-edge" width="100%" height={ROWS * CELL} aria-hidden="true" shapeRendering="crispEdges">
        <defs>
          <pattern id="hero-dither" width={8 * CELL} height={ROWS * CELL} patternUnits="userSpaceOnUse">
            <path d={edge} fill="var(--canvas)" />
          </pattern>
        </defs>
        <rect width="100%" height="100%" fill="url(#hero-dither)" />
      </svg>
      <a className="hero-more" href="#how">How it works <span aria-hidden="true">↓</span></a>
    </header>
  );
}
