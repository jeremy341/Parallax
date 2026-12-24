import type { ReactNode } from "react";
import Logo from "./Logo";
import { REPO } from "./ui";

const links = [["what", "What it is"], ["views", "Two views"], ["limits", "Limits"], ["features", "Features"], ["privacy", "Privacy"], ["faq", "FAQ"]];

// The floating nav appears once the hero has scrolled away and marks the section being read.
// Rendered hidden at build time; landing/behaviour.ts shows it.
export default function Nav({ githubIcon }: { githubIcon: ReactNode }) {
  return (
    <nav
      aria-label="Sections"
      className="pointer-events-none fixed inset-x-0 top-3 z-50 flex justify-center px-3 transition-[opacity,translate,visibility] duration-200 ease-[cubic-bezier(.23,1,.32,1)] motion-reduce:transition-none invisible -translate-y-2 opacity-0"
    >
      <div className="pointer-events-auto relative flex max-w-full items-center gap-1 rounded-full border border-line bg-card/90 p-[7px] backdrop-blur-[14px]">
        <a className="mr-1.5 grid h-[34px] place-items-center border-r border-line pr-3 pl-2.5 max-[861px]:mr-0 max-[861px]:border-0" href="#top" aria-label="Back to top">
          <Logo className="w-7" />
        </a>
        {links.map(([id, text]) => (
          <a
            key={id}
            href={`#${id}`}
            data-section={id}
            className="rounded-full px-3 py-[7px] text-[14px] font-medium whitespace-nowrap text-dim transition-colors duration-150 hover:text-ink aria-[current=location]:bg-accent-tint aria-[current=location]:text-accent-text motion-reduce:transition-none max-[861px]:hidden"
          >
            {text}
          </a>
        ))}
        <a className="ml-1 rounded-full px-3 py-[7px] text-[14px] font-medium whitespace-nowrap text-dim hover:text-ink" href="/docs/">
          Docs
        </a>
        <a className="ml-2.5 grid h-9 w-11 shrink-0 place-items-center rounded-full bg-accent text-accent-ink hover:bg-accent-hover" href={REPO} aria-label="GitHub">
          {githubIcon}
        </a>
      </div>
    </nav>
  );
}
