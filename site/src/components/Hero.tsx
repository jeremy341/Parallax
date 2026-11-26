import type { ReactNode } from "react";
import Logo from "./Logo";
import Wave from "./Wave";
import { REPO, btn, btnQuiet, wrap } from "./ui";

// `children` is the mark island, passed in from the page so that only the mark ships JavaScript here.
export default function Hero({ children }: { children?: ReactNode }) {
  return (
    <header className="relative flex min-h-[max(100svh,720px)] flex-col overflow-hidden bg-black pb-[112px]">
      <div className={`${wrap} relative z-[3] flex items-center justify-between gap-4 pt-[26px]`}>
        <a className="flex items-center gap-3 text-[23px] font-bold tracking-[-.025em]" href="/">
          <Logo className="w-9" />
          <span>Parallax</span>
        </a>
        <div className="flex gap-2.5">
          <a className={btnQuiet} href="/docs/">Docs</a>
          <a className={btnQuiet} href={REPO}>GitHub</a>
        </div>
      </div>

      <div className={`${wrap} pointer-events-none relative z-[3] flex flex-1 flex-col justify-center pt-12 max-[981px]:flex-none max-[981px]:pt-14`}>
        <div className="pointer-events-auto max-w-[50%] max-[981px]:max-w-none">
          <h1 className="text-[clamp(42px,5.2vw,76px)] leading-[1.06] font-medium tracking-[-.04em] text-balance">
            Two views. <strong className="block font-extrabold">One honest hour.</strong>
          </h1>
          <p className="mt-[22px] max-w-[30em] text-[clamp(18px,1.6vw,22px)] leading-normal text-dim">
            A passive tracker for building with AI agents. It keeps its log on your computer.
          </p>
          <div className="mt-8 flex flex-wrap gap-3">
            <a className={btn} href="/docs/counting-rule/">How it counts</a>
            <a className={btnQuiet} href="#privacy">What gets logged</a>
          </div>
        </div>
      </div>

      {/* beside the text on wide screens, running off the right edge; under it on narrow ones */}
      <div className="pointer-events-none absolute top-1/2 right-[-7vw] z-[1] w-[54vw] -translate-y-1/2 max-[981px]:static max-[981px]:mt-14 max-[981px]:mr-[-12vw] max-[981px]:w-auto max-[981px]:translate-y-0 max-[981px]:pl-(--gut)">
        {children}
      </div>

      <a className="absolute bottom-[26px] left-1/2 z-[3] flex -translate-x-1/2 gap-3.5 rounded-xl bg-card-2 px-[18px] py-3 font-medium whitespace-nowrap shadow-lift" href="#what">
        Scroll to learn more <span className="animate-nudge motion-reduce:animate-none" aria-hidden="true">↓</span>
      </a>
      <Wave fill="var(--coal)" />
    </header>
  );
}
