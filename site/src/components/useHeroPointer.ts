import { useRef, type PointerEvent } from "react";

const pointerMotion = "(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)";

export function useHeroPointer<Layer extends HTMLElement | SVGElement>(travel: number) {
  const upper = useRef<Layer>(null);
  const lower = useRef<Layer>(null);

  function shift(offset: number) {
    upper.current?.style.setProperty("--hero-pointer-shift", `${offset}px`);
    lower.current?.style.setProperty("--hero-pointer-shift", `${-offset}px`);
  }

  function move(event: PointerEvent) {
    if (event.pointerType === "touch" || !window.matchMedia(pointerMotion).matches) return;
    // Measure the stationary wrapper so moving either layer cannot affect the next offset.
    const box = event.currentTarget.getBoundingClientRect();
    const position = ((event.clientX - box.left) / box.width) * 2 - 1;
    shift(Math.max(-1, Math.min(1, position)) * travel);
  }

  return { upper, lower, move, reset: () => shift(0) };
}
