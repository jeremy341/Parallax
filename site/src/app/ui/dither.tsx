// The home page's ordered (Bayer) dither, for the app: a static pixel edge, and a small canvas that answers the
// pointer. The canvas only animates while something is moving, and stays still under reduced motion.
import { useEffect, useId, useRef } from "react";

let bayer = [[0]];
for (let size = 1; size < 8; size *= 2) {
  bayer = Array.from({ length: size * 2 }, (_, y) => Array.from({ length: size * 2 }, (_, x) =>
    4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1]));
}
const limit = (col: number, row: number) => (bayer[row & 7][col & 7] + 0.5) / 64;

const EDGE_CELL = 6;

/** A strip that fills with `fill` pixels towards the bottom, or towards the top when `flip` is set. */
export function DitherEdge({ rows = 7, fill, flip = false, className = "" }: { rows?: number; fill: string; flip?: boolean; className?: string }) {
  // Two can share a page, so each needs its own pattern. useId's punctuation is not safe inside url().
  const id = `dither-${useId().replace(/[^\w-]/g, "")}`;
  const squares = Array.from({ length: rows * 8 }, (_, i) => ({ x: i % 8, y: Math.floor(i / 8) }))
    .filter(({ x, y }) => limit(x, y) < (((flip ? rows - 1 - y : y) + 1) / (rows + 1)) ** 1.4)
    .map(({ x, y }) => `M${x * EDGE_CELL} ${y * EDGE_CELL}h${EDGE_CELL}v${EDGE_CELL}h-${EDGE_CELL}z`)
    .join("");
  return (
    <svg className={className} width="100%" height={rows * EDGE_CELL} shapeRendering="crispEdges" aria-hidden="true">
      <defs>
        <pattern id={id} width={8 * EDGE_CELL} height={rows * EDGE_CELL} patternUnits="userSpaceOnUse">
          <path d={squares} style={{ fill }} />
        </pattern>
      </defs>
      <rect width="100%" height="100%" fill={`url(#${id})`} />
    </svg>
  );
}

const CELL = 5;
// Canvas pixels are little-endian ABGR: --hero-deep.
const DEEP = 0xff12438f;

/** The logo as drawn in brand/parallax-mark.svg, in its units. On the orange, the long bars are paper. */
const BARS = [
  { x: 6, y: 16, w: 12, face: "var(--hero-ink)" },
  { x: 20, y: 16, w: 24, face: "var(--hero-paper)" },
  { x: 20, y: 35, w: 24, face: "var(--hero-paper)" },
  // The logo's fainter block is ink at 35%; solid here, so the extrusion cannot show through it.
  { x: 46, y: 35, w: 12, face: "color-mix(in srgb, var(--hero-ink) 35%, var(--hero))" },
];
const TALL = 13;
const DEPTH = 2.6;
const PIXEL = DEPTH / 4;

/**
 * The whole logo, large, on an orange field: solid faces, with the dither only on the extrusion. It goes straight
 * down, as the app's other slabs do, so both gaps stay clear. DitherField tilts it a little towards the pointer.
 */
export function HeroMark() {
  const id = `mark-${useId().replace(/[^\w-]/g, "")}`;
  const dots = Array.from({ length: 64 }, (_, i) => ({ x: i % 8, y: Math.floor(i / 8) }))
    .filter(({ x, y }) => limit(x, y) < 0.72)
    .map(({ x, y }) => `M${x * PIXEL} ${y * PIXEL}h${PIXEL}v${PIXEL}h-${PIXEL}z`)
    .join("");
  return (
    <svg className="app-hero-mark" viewBox={`6 16 52 ${32 + DEPTH}`} shapeRendering="crispEdges" aria-hidden="true">
      <defs>
        <pattern id={id} x="6" y="16" width={8 * PIXEL} height={8 * PIXEL} patternUnits="userSpaceOnUse">
          <path d={dots} style={{ fill: "var(--hero-deep)" }} />
        </pattern>
      </defs>
      {BARS.map(({ x, y, w, face }) => (
        <g key={`${x}-${y}`}>
          <rect x={x} y={y + TALL} width={w} height={DEPTH} fill={`url(#${id})`} />
          <rect x={x} y={y} width={w} height={TALL} style={{ fill: face }} />
        </g>
      ))}
    </svg>
  );
}

/**
 * Behind an orange field: the pointer stirs a dither, a press sends a ring through it, and a HeroMark beside it
 * leans towards the pointer. It listens on its parent, so the content above it keeps its own events.
 */
export function DitherField() {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const host = canvas?.parentElement;
    const context = canvas?.getContext("2d");
    if (!canvas || !host || !context) return;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    let width = 0, height = 0, cols = 0, rows = 0;
    let image: ImageData | undefined;
    let pixels = new Uint32Array(0);
    let heat = new Float32Array(0);
    let rings: { x: number; y: number; born: number }[] = [];
    let previous: { x: number; y: number } | null = null;
    let frame: number | undefined;
    let last = 0;
    const logo = host.querySelector<SVGSVGElement>(".app-hero-mark");

    const draw = (time: number) => {
      if (!image) return;
      pixels.fill(0);
      for (let i = 0; i < heat.length; i++) {
        if (heat[i] > 0 && heat[i] * 0.7 > limit(i % cols, Math.floor(i / cols))) pixels[i] = DEEP;
      }
      for (const ring of rings) {
        const age = Math.max(0, time - ring.born) / 1.1;
        const radius = (1 - (1 - age) ** 2) * Math.max(width, height) * 0.6;
        const thick = 40 * (1 - age) + 8;
        for (let row = 0; row < rows; row++) {
          for (let col = 0; col < cols; col++) {
            const near = 1 - Math.abs(Math.hypot((col + 0.5) * CELL - ring.x, (row + 0.5) * CELL - ring.y) - radius) / thick;
            if (near > 0 && near * 0.85 * (1 - age) > limit(col, row)) pixels[row * cols + col] = DEEP;
          }
        }
      }
      context.putImageData(image, 0, 0);
    };

    const size = () => {
      width = host.clientWidth;
      height = host.clientHeight;
      if (!width || !height) return;
      cols = Math.ceil(width / CELL);
      rows = Math.ceil(height / CELL);
      canvas.width = cols;
      canvas.height = rows;
      canvas.style.width = `${cols * CELL}px`;
      canvas.style.height = `${rows * CELL}px`;
      image = context.createImageData(cols, rows);
      pixels = new Uint32Array(image.data.buffer);
      heat = new Float32Array(cols * rows);
      draw(last);
    };

    const tick = (stamp: number) => {
      frame = undefined;
      const time = stamp / 1000;
      if (time - last >= 0.03) {
        last = time;
        let warmest = 0;
        for (let i = 0; i < heat.length; i++) {
          heat[i] = heat[i] > 0.03 ? heat[i] * 0.9 : 0;
          if (heat[i] > warmest) warmest = heat[i];
        }
        rings = rings.filter((ring) => time - ring.born < 1.1);
        draw(time);
        if (warmest === 0 && !rings.length) return;
      }
      wake();
    };
    function wake() {
      if (frame === undefined) frame = requestAnimationFrame(tick);
    }

    const locate = (event: PointerEvent) => {
      const own = host.getBoundingClientRect();
      return { x: event.clientX - own.left, y: event.clientY - own.top };
    };
    const move = (event: PointerEvent) => {
      if (still.matches || !cols || event.pointerType === "touch") return;
      const point = locate(event);
      // The whole mark leans as one piece, a few degrees at most, so its bars stay aligned.
      if (logo) logo.style.transform = `perspective(700px) rotateX(${(0.5 - point.y / height) * 8}deg) rotateY(${(point.x / width - 0.5) * 10}deg)`;
      const radius = 7;
      const from = previous ?? point;
      const steps = Math.max(1, Math.ceil(Math.hypot(point.x - from.x, point.y - from.y) / (CELL * 3)));
      for (let s = 1; s <= steps; s++) {
        const cx = (from.x + ((point.x - from.x) * s) / steps) / CELL;
        const cy = (from.y + ((point.y - from.y) * s) / steps) / CELL;
        for (let row = Math.max(0, Math.floor(cy - radius)); row <= Math.min(rows - 1, cy + radius); row++) {
          for (let col = Math.max(0, Math.floor(cx - radius)); col <= Math.min(cols - 1, cx + radius); col++) {
            const value = 1 - Math.hypot(col - cx, row - cy) / radius;
            if (value > heat[row * cols + col]) heat[row * cols + col] = value;
          }
        }
      }
      previous = point;
      wake();
    };
    const press = (event: PointerEvent) => {
      // Controls keep their own press.
      if (still.matches || (event.target as Element).closest("a, button, input, label, [role=slider]")) return;
      rings.push({ ...locate(event), born: performance.now() / 1000 });
      wake();
    };
    const leave = () => {
      previous = null;
      if (logo) logo.style.transform = "";
    };

    const observer = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(size);
    observer?.observe(host);
    size();
    host.addEventListener("pointermove", move);
    host.addEventListener("pointerdown", press);
    host.addEventListener("pointerleave", leave);
    return () => {
      observer?.disconnect();
      if (frame !== undefined) cancelAnimationFrame(frame);
      host.removeEventListener("pointermove", move);
      host.removeEventListener("pointerdown", press);
      host.removeEventListener("pointerleave", leave);
    };
  }, []);

  return <canvas ref={ref} className="app-hero-field" aria-hidden="true" />;
}
