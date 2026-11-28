import type { ReactNode } from "react";
import { day, hm } from "../lib/day";

export type HeroVariant = "large" | "side-notes" | "ascii" | "ascii-color" | "bricolage";

const glyphs = {
  P: ["#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    "],
  A: [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
  R: ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"],
  L: ["#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####"],
  X: ["#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #"],
};
const letters = ["P", "A", "R", "A", "L", "L", "A", "X"] as const;
const wordmark = glyphs.P.map((_, row) => letters.map((letter) => glyphs[letter][row]).join("  "));

export function HeroWordmark({ colored }: { colored: boolean }) {
  return (
    <pre
      aria-hidden="true"
      className="w-max max-w-none font-mono text-[clamp(8px,2.65vw,29px)] leading-[.95] font-normal text-ink"
    >
      {wordmark.map((line, row) => (
        <span key={row} className={`block ${colored ? row < 4 ? "-translate-x-[.22em] text-cyan" : "translate-x-[.22em] text-magenta" : ""}`}>
          {line}
        </span>
      ))}
    </pre>
  );
}

export function HeroSideReadings({ children }: { children: ReactNode }) {
  return (
    <figure className="grid w-full grid-cols-[minmax(152px,1fr)_minmax(0,5.25fr)_minmax(152px,1fr)] items-center gap-x-[clamp(18px,2.5vw,44px)] gap-y-4 max-[880px]:max-w-[550px] max-[880px]:grid-cols-2">
      <div className="col-start-2 row-start-1 mx-auto w-full max-w-[max(580px,calc(160svh-560px))] max-[880px]:col-span-2 max-[880px]:col-start-1 max-[880px]:max-w-[460px]">
        {children}
      </div>
      <dl className="col-start-1 row-start-1 text-left max-[880px]:row-start-2">
        <dt className="font-mono text-xs text-dim">Agent running</dt>
        <dd className="mt-1 text-[clamp(23px,3.4vw,48px)] leading-tight font-semibold tracking-tight text-cyan tabular-nums">
          {hm(day.views.agentSeconds)}
        </dd>
      </dl>
      <dl className="col-start-3 row-start-1 text-right max-[880px]:col-start-2 max-[880px]:row-start-2">
        <dt className="font-mono text-xs text-dim">Keyboard or mouse input</dt>
        <dd className="mt-1 text-[clamp(23px,3.4vw,48px)] leading-tight font-semibold tracking-tight text-magenta tabular-nums">
          {hm(day.views.youSeconds)}
        </dd>
      </dl>
      <figcaption className="col-span-full text-xs text-subtle">Two readings from one logged day</figcaption>
    </figure>
  );
}
