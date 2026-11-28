import type { CSSProperties } from "react";
import { useHeroPointer } from "./useHeroPointer";
import "../styles/split-wordmark.css";

function Pixels({ rows, startRow }: { rows: readonly string[]; startRow: number }) {
  return rows.flatMap((row, y) => [...row].map((cell, x) => (
    cell === "." ? null : (
      <span
        key={y + ":" + x}
        className="split-wordmark-pixel"
        data-dim={cell === "+" || undefined}
        style={{ gridColumnStart: x + 1, gridRowStart: startRow + y + 1 }}
      />
    )
  )));
}

export default function SplitWordmark({ artwork }: {
  artwork: { rows: readonly string[]; shape?: "square" | "round" };
}) {
  const { upper, lower, move, reset } = useHeroPointer<HTMLDivElement>(16);
  const { rows } = artwork;
  const split = Math.ceil(rows.length / 2);
  const columns = Math.max(...rows.map((row) => row.length));
  const top = rows.slice(0, split);
  const bottom = rows.slice(split);
  const dimensions = { "--wordmark-columns": columns, "--wordmark-rows": rows.length } as CSSProperties;

  return (
    <div className="split-wordmark" onPointerMove={move} onPointerLeave={reset} role="img" aria-label="Parallax">
      {artwork.shape ? (
        <div className="split-wordmark-pixels" data-shape={artwork.shape} style={dimensions} aria-hidden="true">
          <div ref={upper} className="split-wordmark-plane split-wordmark-upper">
            <Pixels rows={top} startRow={0} />
          </div>
          <div ref={lower} className="split-wordmark-plane split-wordmark-lower">
            <Pixels rows={bottom} startRow={split} />
          </div>
        </div>
      ) : (
        <div className="split-wordmark-ascii" style={dimensions} aria-hidden="true">
          <div ref={upper} className="split-wordmark-upper"><pre>{top.join("\n")}</pre></div>
          <div ref={lower} className="split-wordmark-lower"><pre>{bottom.join("\n")}</pre></div>
        </div>
      )}
    </div>
  );
}
