import { useEffect, useState } from "react";
import Logo from "./Logo";
import { REPO } from "./ui";

const links = [["what", "What it is"], ["how", "How it counts"], ["views", "Two views"], ["limits", "Limits"], ["features", "Features"], ["privacy", "Privacy"], ["faq", "FAQ"]];

// The floating pill that appears once the hero has scrolled away, marking the section being read.
export default function Nav() {
  const [shown, setShown] = useState(false);
  const [active, setActive] = useState<string | null>(null);

  useEffect(() => {
    let queued = false;
    const update = () => {
      queued = false;
      setShown(window.scrollY > window.innerHeight * 0.6);
      const line = window.innerHeight * 0.4;
      let current: string | null = null;
      for (const [id] of links) {
        const section = document.getElementById(id);
        if (section && section.getBoundingClientRect().top <= line) current = id;
      }
      setActive(current);
    };
    const onScroll = () => {
      if (queued) return;
      queued = true;
      requestAnimationFrame(update);
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    update();
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  return (
    <nav
      aria-label="Sections"
      className={`pointer-events-none fixed inset-x-0 top-3 z-50 flex justify-center px-3 transition-[opacity,translate,visibility] duration-200 ${shown ? "visible translate-y-0 opacity-100" : "invisible -translate-y-4 opacity-0"}`}
    >
      <div className="pointer-events-auto flex max-w-full items-center gap-1 rounded-[15px] bg-[rgba(36,36,45,.86)] p-[7px] shadow-lift backdrop-blur-[14px]">
        <a className="mr-1.5 grid h-[34px] place-items-center border-r border-line pr-3 pl-2.5 max-[861px]:mr-0 max-[861px]:border-0" href="#top" aria-label="Back to top">
          <Logo className="w-7" />
        </a>
        {links.map(([id, text]) => (
          <a
            key={id}
            href={`#${id}`}
            data-active={active === id || undefined}
            className="rounded-lg px-3 py-[7px] text-[14px] font-medium whitespace-nowrap text-dim hover:text-ink data-active:bg-[rgba(255,255,255,.1)] data-active:text-ink max-[861px]:hidden"
          >
            {text}
          </a>
        ))}
        <a className="ml-1 rounded-lg px-3 py-[7px] text-[14px] font-medium whitespace-nowrap text-dim hover:text-ink" href="/docs/">
          Docs
        </a>
        <a className="ml-2.5 rounded-lg bg-ink px-3.5 py-[7px] text-[14px] font-semibold text-black" href={REPO}>
          GitHub
        </a>
      </div>
    </nav>
  );
}
