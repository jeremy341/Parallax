"use client";

// Evidence on the left, the decision on the right, with a divider to drag. Adapted from loadout's ReviewSplit; see NOTICE.md.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { readStored, writeStored } from "@/lib/stored";

const STORE = "parallax-review-panel";
const [MIN, USUAL, MAX] = [360, 480, 720];

export function Split({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(USUAL);
  const dragging = useRef(false);
  const latest = useRef(USUAL);
  const apply = (next: number) => {
    const most = box.current ? Math.min(MAX, box.current.clientWidth * 0.55) : MAX;
    latest.current = Math.round(Math.max(MIN, Math.min(next, most)));
    setWidth(latest.current);
  };
  const save = () => writeStored(STORE, String(latest.current));
  useEffect(() => {
    const stored = Number(readStored(STORE));
    if (stored) apply(stored);
  }, []);

  return (
    <div ref={box} className="dk-split" style={{ "--dk-right": `${width}px` } as CSSProperties}>
      {children}
      <div
        role="separator" aria-orientation="vertical" aria-label="Resize the decision panel" aria-valuenow={width} aria-valuemin={MIN} aria-valuemax={MAX}
        title="Drag to resize. Double-click to reset." tabIndex={0} className="dk-handle"
        onPointerDown={(e) => { e.preventDefault(); e.currentTarget.setPointerCapture(e.pointerId); dragging.current = true; }}
        onPointerMove={(e) => dragging.current && box.current && apply(box.current.getBoundingClientRect().right - e.clientX - 8)}
        onPointerUp={() => { if (dragging.current) save(); dragging.current = false; }}
        onDoubleClick={() => { apply(USUAL); save(); }}
        onKeyDown={(e) => {
          if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
          e.preventDefault();
          apply(latest.current + (e.key === "ArrowLeft" ? 24 : -24));
          save();
        }}
      />
    </div>
  );
}
