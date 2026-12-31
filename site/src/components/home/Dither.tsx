// The ordered dither the hero mark is drawn with, as a band that lets one section dissolve into the next.
export const CELL = 6;
export const ROWS = 14;
const BAYER = [
  [0, 32, 8, 40, 2, 34, 10, 42], [48, 16, 56, 24, 50, 18, 58, 26], [12, 44, 4, 36, 14, 46, 6, 38], [60, 28, 52, 20, 62, 30, 54, 22],
  [3, 35, 11, 43, 1, 33, 9, 41], [51, 19, 59, 27, 49, 17, 57, 25], [15, 47, 7, 39, 13, 45, 5, 37], [63, 31, 55, 23, 61, 29, 53, 21],
];
const path = Array.from({ length: ROWS * 8 }, (_, i) => ({ x: i % 8, y: Math.floor(i / 8) }))
  .filter(({ x, y }) => (BAYER[y % 8][x] + 0.5) / 64 < ((y + 1) / ROWS) ** 1.5)
  .map(({ x, y }) => `M${x * CELL} ${y * CELL}h${CELL}v${CELL}h-${CELL}z`)
  .join("");

// It sits at the bottom of the upper section and rises in `color`, the ground of the one below.
export default function DitherEdge({ id, color, className }: { id: string; color: string; className: string }) {
  return (
    <svg className={className} width="100%" height={ROWS * CELL} aria-hidden="true" shapeRendering="crispEdges">
      <defs>
        <pattern id={id} width={8 * CELL} height={ROWS * CELL} patternUnits="userSpaceOnUse">
          <path d={path} fill={color} />
        </pattern>
      </defs>
      <rect width="100%" height="100%" fill={`url(#${id})`} />
    </svg>
  );
}
