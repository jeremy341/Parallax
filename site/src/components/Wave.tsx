import type { CSSProperties } from "react";

// The drifting edge between two sections (styles in app.css). `fill` is the colour of the neighbouring section.
// edge="bottom" carries the NEXT section's colour; edge="top" is flipped and carries the PREVIOUS one down.
export default function Wave({ fill, edge = "bottom" }: { fill: string; edge?: "top" | "bottom" }) {
  return (
    <div className={`wave ${edge === "top" ? "-top-px -scale-y-100" : "-bottom-px"}`} style={{ "--fill": fill } as CSSProperties} aria-hidden="true">
      <i />
      <i />
    </div>
  );
}
