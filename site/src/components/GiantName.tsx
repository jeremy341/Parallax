import { useEffect, useState, type CSSProperties, type PointerEvent } from "react";
import Logo from "./Logo";

const layer =
  "font-sans text-[112px] font-extrabold tracking-[-.045em] transition-[transform,opacity] duration-[450ms] ease-[cubic-bezier(.2,.8,.2,1)] motion-reduce:transition-none";

// The name as large as the page is wide, split into the two views. It snaps together when the pointer reaches
// its middle, or on a click or tap. Under reduced motion it is shown lined up.
export default function GiantName() {
  const [p, setP] = useState(1); // how far apart the two views sit, -1 to 1
  const [aligned, setAligned] = useState(false);
  const [follows, setFollows] = useState(false);

  useEffect(() => {
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    setFollows(!still && window.matchMedia("(hover: hover) and (pointer: fine)").matches);
  }, []);

  const move = (e: PointerEvent<HTMLDivElement>) => {
    if (!follows) return;
    const box = e.currentTarget.getBoundingClientRect();
    const next = Math.max(-1, Math.min(1, ((e.clientX - box.left) / box.width - 0.5) * 2));
    setP(next);
    setAligned(Math.abs(next) < 0.16);
  };
  const leave = () => {
    if (!follows) return;
    setP(1);
    setAligned(false);
  };
  const shift = (direction: 1 | -1) => (aligned ? "none" : `translateX(calc(var(--p) * ${direction * 6}px))`);

  return (
    <div
      id="closing-wordmark"
      data-split
      data-aligned={aligned}
      onPointerMove={move}
      onPointerLeave={leave}
      onClick={() => setAligned((on) => !on)}
      style={{ "--p": p } as CSSProperties}
      className="mt-[clamp(72px,10vw,150px)] mb-[clamp(40px,5vw,72px)] flex cursor-pointer items-center gap-[3vw] select-none [-webkit-tap-highlight-color:transparent] motion-reduce:[--p:0]!"
    >
      <Logo className="w-[20%] flex-none" />
      <svg className="isolate min-w-0 flex-1 overflow-visible" viewBox="-10 0 520 112" role="img" aria-label="Parallax">
        <text data-layer="a" className={`${layer} fill-cyan`} style={{ transform: shift(-1) }} x="0" y="86" textLength="500" lengthAdjust="spacingAndGlyphs">Parallax</text>
        <text data-layer="y" className={`${layer} fill-magenta mix-blend-screen`} style={{ transform: shift(1) }} x="0" y="86" textLength="500" lengthAdjust="spacingAndGlyphs">Parallax</text>
        <text data-layer="w" className={`${layer} fill-ink motion-reduce:opacity-100 ${aligned ? "opacity-100" : "opacity-0"}`} x="0" y="86" textLength="500" lengthAdjust="spacingAndGlyphs">Parallax</text>
      </svg>
    </div>
  );
}
