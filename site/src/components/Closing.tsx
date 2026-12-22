import type { ReactNode } from "react";
import { REPO, band, wrap } from "./ui";

// Closing call to action. `children` is the giant name island.
export default function Closing({ children }: { children?: ReactNode }) {
  return (
    <footer className={`${band} !pb-8 border-t border-line bg-canvas`}>
      <div className={`${wrap} grid gap-[clamp(44px,6vw,88px)]`}>
        <div className="grid justify-items-center gap-[18px] text-center">
          <h2 className="text-[clamp(32px,4.4vw,56px)] leading-[1.12] font-medium tracking-[-.035em] text-balance">
            Two views. <strong className="font-extrabold">One honest hour.</strong>
          </h2>
          <p className="text-[18px] text-dim">Free and open source. Still early, and it says so.</p>
          <a className="mt-3.5 flex w-[min(560px,100%)] items-center justify-between rounded-full bg-accent px-8 py-5 text-[21px] font-semibold text-accent-ink hover:bg-accent-hover" href={REPO}>
            View on GitHub <span aria-hidden="true">→</span>
          </a>
        </div>
        {children}
        <div className="flex flex-wrap justify-between gap-x-5 gap-y-2 border-t border-line pt-[22px] text-[13px] text-subtle">
          <span>AGPL-3.0. Not an official Hack Club product.</span>
          <span>
            <a className="underline" href="/docs/">Docs</a> · <a className="underline" href={REPO}>GitHub</a> · <a className="underline" href="/docs/credits/">Licence</a>
          </span>
        </div>
      </div>
    </footer>
  );
}
