import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import Logo from "./Logo";
import { REPO } from "./ui";

const links = [["what", "What it is"], ["views", "Two views"], ["limits", "Limits"], ["features", "Features"], ["privacy", "Privacy"], ["faq", "FAQ"]];

// The floating nav appears once the hero has scrolled away and marks the section being read.
export default function Nav({ githubIcon }: { githubIcon: ReactNode }) {
  const [shown, setShown] = useState(false);
  const [active, setActive] = useState<string | null>(null);
  const [markerX, setMarkerX] = useState<number | null>(null);
  const bar = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let frame: number | undefined;
    const update = () => {
      frame = undefined;
      setShown(window.scrollY > window.innerHeight * 0.6);
      const line = window.innerHeight * 0.4;
      let current: string | null = null;
      for (const [id] of links) {
        const section = document.getElementById(id);
        if (section && section.getBoundingClientRect().top <= line) current = id;
      }
      setActive(current);
    };
    const queueUpdate = () => {
      frame ??= requestAnimationFrame(update);
    };
    window.addEventListener("scroll", queueUpdate, { passive: true });
    window.addEventListener("resize", queueUpdate);
    update();
    return () => {
      window.removeEventListener("scroll", queueUpdate);
      window.removeEventListener("resize", queueUpdate);
      if (frame !== undefined) cancelAnimationFrame(frame);
    };
  }, []);

  useLayoutEffect(() => {
    const track = bar.current;
    const link = track?.querySelector<HTMLElement>('[aria-current="location"]');
    if (!track || !link) {
      setMarkerX(null);
      return;
    }

    const measure = () => setMarkerX(link.offsetWidth ? link.offsetLeft + link.offsetWidth / 2 : null);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(track);
    observer.observe(link);
    return () => observer.disconnect();
  }, [active]);

  return (
    <nav
      aria-label="Sections"
      className={`pointer-events-none fixed inset-x-0 top-3 z-50 flex justify-center px-3 transition-[opacity,translate,visibility] duration-200 ease-[cubic-bezier(.23,1,.32,1)] motion-reduce:transition-none ${shown ? "visible translate-y-0 opacity-100" : "invisible -translate-y-2 opacity-0"}`}
    >
      <div ref={bar} className="pointer-events-auto relative flex max-w-full items-center gap-1 rounded-lg bg-[rgba(36,36,45,.86)] p-[7px] shadow-lift backdrop-blur-[14px]">
        <a className="mr-1.5 grid h-[34px] place-items-center border-r border-line pr-3 pl-2.5 max-[861px]:mr-0 max-[861px]:border-0" href="#top" aria-label="Back to top">
          <Logo className="w-7" />
        </a>
        {links.map(([id, text]) => (
          <a
            key={id}
            href={`#${id}`}
            aria-current={active === id ? "location" : undefined}
            className="rounded-sm px-3 pt-[5px] pb-[9px] text-[14px] font-medium whitespace-nowrap text-dim transition-colors duration-150 hover:text-ink aria-[current=location]:text-ink motion-reduce:transition-none max-[861px]:hidden"
          >
            {text}
          </a>
        ))}
        <a className="ml-1 rounded-sm px-3 py-[7px] text-[14px] font-medium whitespace-nowrap text-dim hover:text-ink" href="/docs/">
          Docs
        </a>
        <a className="ml-2.5 grid h-9 w-11 shrink-0 place-items-center rounded-sm bg-ink text-black hover:bg-white" href={REPO} aria-label="GitHub">
          {githubIcon}
        </a>
        {markerX !== null && (
          <span className="section-nav-marker max-[861px]:hidden" style={{ transform: "translateX(" + markerX + "px)" }} aria-hidden="true" />
        )}
      </div>
    </nav>
  );
}
