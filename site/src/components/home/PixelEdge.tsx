// One flat field turning into the next through the ordered dither the hero is drawn with.
const CELL = 6;
const ROWS = 9;

let bayer = [[0]];
for (let size = 1; size < 8; size *= 2) {
  bayer = Array.from({ length: size * 2 }, (_, y) => Array.from({ length: size * 2 }, (_, x) =>
    4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1]));
}
const squares = Array.from({ length: ROWS * 8 }, (_, i) => ({ x: i % 8, y: Math.floor(i / 8) }))
  .filter(({ x, y }) => (bayer[y % 8][x] + 0.5) / 64 < ((y + 1) / (ROWS + 1)) ** 1.3)
  .map(({ x, y }) => `M${x * CELL} ${y * CELL}h${CELL}v${CELL}h-${CELL}z`)
  .join("");

export default function PixelEdge({ name, from, to }: { name: string; from: string; to: string }) {
  return (
    <svg className="pixel-edge" width="100%" height={ROWS * CELL} style={{ background: from }} shapeRendering="crispEdges" aria-hidden="true">
      <defs>
        <pattern id={`edge-${name}`} width={8 * CELL} height={ROWS * CELL} patternUnits="userSpaceOnUse">
          <path d={squares} style={{ fill: to }} />
        </pattern>
      </defs>
      <rect width="100%" height="100%" fill={`url(#edge-${name})`} />
    </svg>
  );
}
