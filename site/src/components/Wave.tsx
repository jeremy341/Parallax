import type { CSSProperties } from "react";

// The solid wave meets the neighboring section. The offset layer echoes its edge.
export default function Wave({ fill, edge = "bottom" }: { fill: string; edge?: "top" | "bottom" }) {
  return (
    <div className="section-wave" data-edge={edge} style={{ "--wave-fill": fill } as CSSProperties} aria-hidden="true">
      <span />
      <span />
    </div>
  );
}
