import type { ReactNode } from "react";
import { HeroSideReadings, HeroWordmark, type HeroVariant } from "./HeroArtwork";
import Logo from "./Logo";
import Wave from "./Wave";
import { REPO, btn, btnQuiet, wrap } from "./ui";

// The interactive artwork is passed in as an island by the homepage.
export default function Hero({ children, githubIcon, variant, customWordmark }: {
  children?: ReactNode;
  githubIcon: ReactNode;
  variant?: HeroVariant;
  customWordmark: boolean;
}) {
  const ascii = variant === "ascii" || variant === "ascii-color";
  const standardMark = !variant && !customWordmark;

  return (
    <header className={`relative flex ${standardMark ? "min-h-[max(100svh,600px)]" : "min-h-[max(100svh,720px)]"} flex-col overflow-hidden bg-black pb-[clamp(88px,12svh,112px)]`}>
      <div className={`${wrap} relative z-[3] flex items-center justify-between gap-4 pt-[26px]`}>
        <a className="flex items-center gap-3 text-[23px] font-bold tracking-[-.025em]" href="/">
          <Logo className="w-9" />
          <span>Parallax</span>
        </a>
        <div className="flex gap-2.5">
          <a className={btnQuiet} href="/docs/">Docs</a>
          <a className={`${btnQuiet} w-[46px] !px-0`} href={REPO} aria-label="GitHub">
            {githubIcon}
          </a>
        </div>
      </div>

      <div className={`${wrap} relative z-[3] flex flex-1 flex-col items-center justify-center pt-10 pb-6 text-center`}>
        {ascii ? (
          <HeroWordmark colored={variant === "ascii-color"} />
        ) : variant === "large" ? (
          <div className="w-[min(86vw,700px,82svh)]">{children}</div>
        ) : variant === "side-notes" ? (
          <HeroSideReadings>{children}</HeroSideReadings>
        ) : standardMark ? (
          <div className="w-[min(86vw,690px,max(400px,calc(145svh_-_475px)))]">{children}</div>
        ) : (
          <div className="w-full max-w-[clamp(460px,62vw,868px)]">{children}</div>
        )}
        <h1 className={standardMark
          ? "!mt-[clamp(38px,5.2svh,48px)] text-[clamp(26px,3vw,38px)] leading-[1.15] font-medium tracking-[-.02em] text-balance"
          : "mt-[clamp(24px,3vw,40px)] text-[clamp(26px,3.6vw,52px)] leading-[1.15] font-medium tracking-[-.025em] text-balance"}>
          <span className="hero-headline-first inline-block">Two views.</span>{" "}
          <strong className="hero-headline-second inline-block font-extrabold">One honest hour.</strong>
        </h1>
        <div className={`${standardMark ? "!mt-[clamp(28px,4.2svh,38px)]" : "mt-6"} flex flex-wrap justify-center gap-2.5`}>
          <a className={btn} href="/docs/install/">Install</a>
          <a className={btnQuiet} href="/auth/login?next=%2Fapp%2F">Sign in</a>
        </div>
      </div>

      <a className="absolute bottom-[26px] left-1/2 z-[3] flex -translate-x-1/2 gap-3.5 rounded-xl bg-card-2 px-[18px] py-3 font-medium whitespace-nowrap shadow-lift" href="#what">
        Scroll to learn more <span className="animate-nudge motion-reduce:animate-none" aria-hidden="true">↓</span>
      </a>
      <Wave fill="var(--coal)" />
    </header>
  );
}
