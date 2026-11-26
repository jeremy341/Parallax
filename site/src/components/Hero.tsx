import type { ReactNode } from "react";
import Logo from "./Logo";
import Wave from "./Wave";
import { day, hm } from "../lib/day";
import { REPO, btn, btnQuiet, card, wrap } from "./ui";

// `children` is the chart island, passed in from the page so that only the chart ships JavaScript here.
export default function Hero({ children }: { children?: ReactNode }) {
  const agentHours = Math.floor(day.views.agentSeconds / 3600);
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

      <div className={`${wrap} relative z-[1] grid flex-1 grid-cols-2 items-center gap-14 pt-12 max-[981px]:grid-cols-1 max-[981px]:gap-11 max-[981px]:pt-14`}>
        <div>
          <h1 className="text-[clamp(42px,5.2vw,76px)] leading-[1.06] font-medium tracking-[-.04em] text-balance">
            Two views. <strong className="block font-extrabold">One honest hour.</strong>
          </h1>
          <p className="mt-[22px] max-w-[30em] text-[clamp(18px,1.6vw,22px)] leading-normal text-dim">
            A passive tracker for building with AI agents. It keeps its log on your computer.
          </p>
          <div className="mt-8 flex flex-wrap gap-3">
            <a className={btn} href="#how">How it counts</a>
            <a className={btnQuiet} href="#privacy">What gets logged</a>
          </div>
        </div>

        <div data-graph className={`${card} grid w-[min(600px,100%)] min-w-0 gap-5 justify-self-end !rounded-[22px] p-[clamp(20px,2.6vw,30px)] max-[981px]:w-auto max-[981px]:justify-self-stretch`}>
          <div>
            <h2 className="text-[clamp(24px,2.4vw,32px)] leading-[1.15] font-bold tracking-[-.028em] text-balance">
              Your agent ran {agentHours} hours. <span className="text-magenta">Did you?</span>
            </h2>
            <p className="mt-2 text-[14px] text-dim">One real day from our own log. That's running time, not hours of work.</p>
          </div>
          {/* holds the card's height while the chart loads */}
          <div className="min-h-[388px] min-w-0 max-[481px]:min-h-[440px]">{children}</div>
          <p className="border-t border-line pt-3.5 text-[13px] text-subtle">
            “Active” means keyboard or mouse input. It doesn't prove anyone was watching. The current rule counted {hm(day.countedSeconds)}.
          </p>
        </div>
      </div>

      <a className="absolute bottom-[26px] left-1/2 z-[3] flex -translate-x-1/2 gap-3.5 rounded-xl bg-card-2 px-[18px] py-3 font-medium whitespace-nowrap shadow-lift" href="#what">
        Scroll to learn more <span className="animate-nudge motion-reduce:animate-none" aria-hidden="true">↓</span>
      </a>
      <Wave fill="var(--coal)" />
    </header>
  );
}
