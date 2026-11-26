import { useEffect, useState, type CSSProperties, type PointerEvent } from "react";

const row = "transition-transform duration-[450ms] ease-[cubic-bezier(.2,.8,.2,1)] motion-reduce:transform-none motion-reduce:transition-none";

// The logo, as large as the right side of the hero. Its two rows are the two views. They sit as the logo until the
// pointer is over it, then slide apart with the pointer's distance from its middle. Without a mouse, or under reduced
// motion, it stays still.
export default function HeroMark() {
  const [p, setP] = useState(0); // how far apart the rows sit, -1 to 1
  const [follows, setFollows] = useState(false);

  useEffect(() => {
    setFollows(window.matchMedia("(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)").matches);
  }, []);

  const move = (e: PointerEvent<SVGGElement>) => {
    if (!follows) return;
    const box = e.currentTarget.getBoundingClientRect();
    setP(Math.max(-1, Math.min(1, ((e.clientX - box.left) / box.width - 0.5) * 2)));
  };

  return (
    <svg data-hero-mark className="block h-auto w-full overflow-visible" viewBox="6 16 52 32" style={{ "--p": p } as CSSProperties} aria-hidden="true">
      <g className="pointer-events-auto" onPointerMove={move} onPointerLeave={() => setP(0)}>
        {/* the hover area: the mark's own box, which does not move, so the gaps between the bars don't flicker */}
        <rect x="6" y="16" width="52" height="32" fill="transparent" />
        <g className={`${row} [transform:translateX(calc(var(--p)*1.6px))]`}>
          <rect x="6" y="16" width="12" height="13" fill="#f4f4f5" />
          <rect x="20" y="16" width="24" height="13" fill="#3ecbf5" />
        </g>
        <g className={`${row} [transform:translateX(calc(var(--p)*-1.6px))]`}>
          <rect x="20" y="35" width="24" height="13" fill="#ff4f9f" />
          <rect x="46" y="35" width="12" height="13" fill="#f4f4f5" fillOpacity=".4" />
        </g>
      </g>
    </svg>
  );
}
