// The home hero, drawn in big pixels with an ordered (Bayer) dither. The logo is four slabs in 3D with its two rows
// at different depths, so moving the viewpoint (pointer or scroll) shifts one against the other: real parallax.
// The pointer also stirs the field, a click sends a ring through it, and the bottom edge is a dithered wave.
// Reduced motion gets one still, complete frame. No library: a few quads on a small 2D canvas.
const hero = document.querySelector<HTMLElement>("[data-hero]");
const place = hero?.querySelector<HTMLElement>("[data-mark]");
const canvas = hero?.querySelector<HTMLCanvasElement>("canvas");
const context = canvas?.getContext("2d");

if (hero && place && canvas && context) {
  // Canvas pixels are little-endian ABGR.
  const PAPER = 0xfff6faff;
  const ORANGE = 0xff2f70d9;
  const DEEP = 0xff12438f;
  const INK = 0xff111111;

  // Dark to light. A face's brightness picks a place on its ramp; the dither mixes the two nearest colours.
  const ramps = { paper: [DEEP, ORANGE, PAPER], ink: [INK, DEEP, ORANGE], faded: [INK, DEEP, ORANGE] };
  // Brightness of each side before the light: front, top, bottom, left, right.
  const tones = { paper: [0.99, 0.74, 0.05, 0.14, 0.04], ink: [0.0, 0.62, 0.2, 0.46, 0.34], faded: [0.26, 0.74, 0.14, 0.42, 0.3] };

  // The logo's blocks around its centre, in logo units. `z` is how near each row stands.
  const blocks = [
    { x: -26, y: -16, w: 12, h: 13, z: 3, kind: "ink" },
    { x: -12, y: -16, w: 24, h: 13, z: 3, kind: "paper" },
    { x: -12, y: 3, w: 24, h: 13, z: -11, kind: "paper" },
    { x: 14, y: 3, w: 12, h: 13, z: -11, kind: "faded" },
  ] as const;
  const DEPTH = 9;
  const CAMERA = 150;
  // Corners are numbered by bits: x (1), y (2), z (4). Each side lists its corners and its outward normal.
  const sides = [
    { corners: [4, 5, 7, 6], normal: [0, 0, 1] },
    { corners: [0, 1, 5, 4], normal: [0, -1, 0] },
    { corners: [2, 3, 7, 6], normal: [0, 1, 0] },
    { corners: [0, 2, 6, 4], normal: [-1, 0, 0] },
    { corners: [1, 3, 7, 5], normal: [1, 0, 0] },
  ];

  let bayer = [[0]];
  for (let size = 1; size < 8; size *= 2) {
    bayer = Array.from({ length: size * 2 }, (_, y) => Array.from({ length: size * 2 }, (_, x) =>
      4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1]));
  }
  const limits = bayer.flat().map((value) => (value + 0.5) / 64);
  const limit = (col: number, row: number) => limits[(row & 7) * 8 + (col & 7)];

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const darkness = matchMedia("(prefers-color-scheme: dark)");

  let cols = 0, rows = 0, cell = 5, unit = 1, centreX = 0, centreY = 0, width = 0, height = 0, edge = 84, ground = 0;
  let image: ImageData, pixels: Uint32Array, heat: Float32Array;

  const readGround = () => {
    const value = parseInt(getComputedStyle(hero).getPropertyValue("--canvas").trim().slice(1), 16);
    ground = (0xff000000 | ((value & 0xff) << 16) | (value & 0xff00) | (value >> 16)) >>> 0;
  };

  const size = () => {
    width = hero.clientWidth;
    height = hero.clientHeight;
    if (!width || !height) return;
    cell = width < 640 ? 4 : 5;
    cols = Math.ceil(width / cell);
    rows = Math.ceil(height / cell);
    canvas.width = cols;
    canvas.height = rows;
    canvas.style.width = `${cols * cell}px`;
    canvas.style.height = `${rows * cell}px`;
    image = context.createImageData(cols, rows);
    pixels = new Uint32Array(image.data.buffer);
    heat = new Float32Array(cols * rows);
    // The layout leaves a box for the mark; the drawing goes where that box is.
    const box = place.getBoundingClientRect();
    const own = hero.getBoundingClientRect();
    unit = box.width / 60;
    centreX = box.left - own.left + box.width / 2;
    centreY = box.top - own.top + box.height / 2;
    edge = width < 640 ? 64 : 84;
    readGround();
    hero.setAttribute("data-drawn", "");
  };

  // Current values ease towards their targets. yaw and pitch are the viewpoint.
  const now = { yaw: -0.5, pitch: 0.34, x: 0, y: 0, scroll: 0 };
  let pointer: { x: number; y: number } | null = null;
  let previous: { x: number; y: number } | null = null;
  let rings: { x: number; y: number; born: number }[] = [];
  let began = 0;

  type Point = [number, number];
  const fill = (quad: Point[], paint: (col: number, row: number, x: number, y: number) => void) => {
    const xs = quad.map((p) => p[0]);
    const ys = quad.map((p) => p[1]);
    const right = Math.min(cols - 1, Math.ceil(Math.max(...xs) / cell));
    const bottom = Math.min(rows - 1, Math.ceil(Math.max(...ys) / cell));
    for (let row = Math.max(0, Math.floor(Math.min(...ys) / cell)); row <= bottom; row++) {
      const y = (row + 0.5) * cell;
      for (let col = Math.max(0, Math.floor(Math.min(...xs) / cell)); col <= right; col++) {
        const x = (col + 0.5) * cell;
        let turn = 0;
        let inside = true;
        for (let e = 0; e < 4 && inside; e++) {
          const [ax, ay] = quad[e];
          const [bx, by] = quad[(e + 1) & 3];
          const cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
          if (cross !== 0) {
            if (turn && cross > 0 !== turn > 0) inside = false;
            turn = cross;
          }
        }
        if (inside) paint(col, row, x, y);
      }
    }
  };

  // The mark: each block's eight corners turned to the viewpoint, then its visible sides, far to near.
  const drawMark = (time: number, appear: number) => {
    const cy = Math.cos(now.yaw), sy = Math.sin(now.yaw);
    const cp = Math.cos(now.pitch), sp = Math.sin(now.pitch);
    const turn = (x: number, y: number, z: number) => {
      const z1 = -x * sy + z * cy;
      return [x * cy + z * sy, y * cp - z1 * sp, y * sp + z1 * cp];
    };
    // Scrolling pulls the rows apart in depth and sideways.
    const spread = now.scroll * 6;
    const solids = blocks.map((block) => {
      const side = block.z > 0 ? -1 : 1;
      const x = block.x + side * spread * 0.6;
      const z = block.z - side * spread;
      const turned = Array.from({ length: 8 }, (_, i) => turn(x + (i & 1) * block.w, block.y + ((i >> 1) & 1) * block.h, z + (i >> 2) * DEPTH));
      const screen: Point[] = turned.map(([px, py, pz]) => {
        const scale = (CAMERA / (CAMERA - pz)) * unit;
        return [centreX + px * scale, centreY + py * scale];
      });
      return { kind: block.kind, turned, screen };
    });

    // Light comes from where the pointer is.
    const lightX = (now.x - centreX) / Math.max(1, width);
    const lightY = (now.y - centreY) / Math.max(1, height);
    const length = Math.hypot(lightX * 2, lightY * 2, 0.8);
    const light = [(lightX * 2) / length, (lightY * 2) / length, 0.8 / length];
    const faces: { quad: Point[]; depth: number; level: number; kind: (typeof blocks)[number]["kind"]; front: boolean }[] = [];
    for (const { kind, turned, screen } of solids) {
      sides.forEach(({ corners, normal }, i) => {
        const facing = turn(normal[0], normal[1], normal[2]);
        const middle = [0, 1, 2].map((axis) => corners.reduce((sum, c) => sum + turned[c][axis], 0) / 4);
        if (-facing[0] * middle[0] - facing[1] * middle[1] + facing[2] * (CAMERA - middle[2]) <= 0) return;
        const lit = facing[0] * light[0] + facing[1] * light[1] + facing[2] * light[2];
        faces.push({ quad: corners.map((c) => screen[c]), depth: middle[2], level: tones[kind][i] + (i ? 0.2 * (lit - 0.25) : 0), kind, front: i === 0 });
      });
    }
    faces.sort((a, b) => a.depth - b.depth);

    const reach = unit * 30;
    // A band of light crosses the slabs every few seconds.
    const sweep = still.matches ? -1e4 : ((time * 0.22) % 1) * (width + height * 2) * 1.2;
    for (const { quad, level, kind, front } of faces) {
      const ramp = ramps[kind];
      fill(quad, (col, row, x, y) => {
        if (appear < 1 && limit(col + 3, row + 5) > appear) return;
        const glow = Math.max(0, 1 - Math.hypot(x - now.x, y - now.y) / reach);
        const band = Math.max(0, 1 - Math.abs(x + y * 0.8 - sweep) / (unit * 7));
        let value = level + glow * (front ? 0.2 : 0.12) + band * 0.16;
        // Front faces fade a little away from the light, so the dither shows without turning to noise.
        if (front && kind === "paper") value -= (1 - glow) * 0.08;
        if (kind === "ink" && front) value = glow * 0.2 + band * 0.22;
        const step = Math.max(0, Math.min(0.999, value)) * (ramp.length - 1);
        const low = Math.floor(step);
        pixels[row * cols + col] = step - low > limit(col, row) ? ramp[low + 1] : ramp[low];
      });
    }
  };

  // Under the mark: what the pointer stirred up, and the rings from clicks.
  const drawField = (time: number) => {
    for (let row = 0, i = 0; row < rows; row++) {
      for (let col = 0; col < cols; col++, i++) {
        const warm = heat[i];
        if (warm > 0.02) {
          heat[i] = warm * 0.92;
          if (warm * 0.72 > limit(col, row)) pixels[i] = DEEP;
        }
      }
    }
    rings = rings.filter((ring) => time - ring.born < 1.4);
    for (const ring of rings) {
      const age = (time - ring.born) / 1.4;
      const radius = (1 - (1 - age) ** 2) * Math.max(width, height) * 0.55;
      const thick = 46 * (1 - age) + 8;
      const strength = 0.85 * (1 - age);
      const top = Math.max(0, Math.floor((ring.y - radius - thick) / cell));
      const bottom = Math.min(rows - 1, Math.ceil((ring.y + radius + thick) / cell));
      for (let row = top; row <= bottom; row++) {
        for (let col = 0; col < cols; col++) {
          const near = 1 - Math.abs(Math.hypot((col + 0.5) * cell - ring.x, (row + 0.5) * cell - ring.y) - radius) / thick;
          if (near > 0 && near * strength > limit(col, row)) pixels[row * cols + col] = DEEP;
        }
      }
    }
  };

  // The page's own colour rises into the orange as a moving, dithered wave.
  const drawEdge = (time: number) => {
    const start = height - edge;
    for (let row = Math.max(0, Math.floor((start - 24) / cell)); row < rows; row++) {
      const y = (row + 0.5) * cell;
      for (let col = 0; col < cols; col++) {
        const x = (col + 0.5) * cell;
        const wave = 11 * Math.sin(x / 120 + time * 0.8) + 6 * Math.sin(x / 47 - time * 1.3);
        const depth = y > height - 12 ? 1 : Math.max(0, (y - start + wave) / (edge - 8));
        if (depth ** 1.5 > limit(col, row)) pixels[row * cols + col] = ground;
      }
    }
  };

  const draw = (time: number) => {
    if (!cols) return;
    pixels.fill(0);
    drawField(time);
    drawMark(time, still.matches ? 1 : Math.min(1, (time - began) / 0.9));
    drawEdge(still.matches ? 0 : time);
    context.putImageData(image, 0, 0);
  };

  const stir = (x: number, y: number) => {
    const radius = 9;
    const from = previous ?? { x, y };
    const steps = Math.max(1, Math.ceil(Math.hypot(x - from.x, y - from.y) / (cell * 3)));
    for (let s = 1; s <= steps; s++) {
      const cx = (from.x + ((x - from.x) * s) / steps) / cell;
      const cy = (from.y + ((y - from.y) * s) / steps) / cell;
      for (let row = Math.max(0, Math.floor(cy - radius)); row <= Math.min(rows - 1, cy + radius); row++) {
        for (let col = Math.max(0, Math.floor(cx - radius)); col <= Math.min(cols - 1, cx + radius); col++) {
          const value = 1 - Math.hypot(col - cx, row - cy) / radius;
          const i = row * cols + col;
          if (value > heat[i]) heat[i] = value;
        }
      }
    }
    previous = { x, y };
  };

  let frame: number | undefined;
  let last = 0;
  let visible = true;
  const tick = (stamp: number) => {
    frame = requestAnimationFrame(tick);
    if (stamp - last < 32) return;
    last = stamp;
    const time = stamp / 1000;
    if (!began) {
      began = time;
      rings.push({ x: centreX, y: centreY, born: time + 0.1 });
    }
    // Without a pointer the viewpoint drifts, and the light circles the mark.
    const goal = pointer
      ? { yaw: -0.22 + Math.max(-0.6, Math.min(0.6, ((pointer.x - centreX) / width) * 1.5)), pitch: 0.2 + Math.max(-0.4, Math.min(0.4, ((centreY - pointer.y) / height) * 1.1)), x: pointer.x, y: pointer.y }
      : { yaw: -0.5 + 0.24 * Math.sin(time * 0.6), pitch: 0.34 + 0.12 * Math.sin(time * 0.43), x: centreX + unit * 24 * Math.cos(time * 0.5), y: centreY + unit * 14 * Math.sin(time * 0.7) };
    const scroll = Math.min(1, window.scrollY / (height * 0.6));
    now.yaw += (goal.yaw - now.yaw) * 0.11;
    now.pitch += (goal.pitch - now.pitch) * 0.11;
    now.x += (goal.x - now.x) * 0.16;
    now.y += (goal.y - now.y) * 0.16;
    now.scroll += (scroll - now.scroll) * 0.2;
    draw(time);
  };

  const rest = () => {
    Object.assign(now, { yaw: -0.5, pitch: 0.34, x: centreX - unit * 10, y: centreY - unit * 12, scroll: 0 });
    heat?.fill(0);
    rings = [];
    draw(0);
  };
  const run = () => {
    const moving = visible && !document.hidden && !still.matches;
    if (moving && frame === undefined) frame = requestAnimationFrame(tick);
    if (!moving && frame !== undefined) {
      cancelAnimationFrame(frame);
      frame = undefined;
    }
    if (still.matches) rest();
  };

  new ResizeObserver(() => {
    size();
    if (still.matches) rest();
    else draw(last / 1000);
  }).observe(hero);
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; run(); }).observe(hero);
  document.addEventListener("visibilitychange", run);
  still.addEventListener("change", run);
  darkness.addEventListener("change", () => { readGround(); draw(last / 1000); });

  const locate = (event: PointerEvent) => {
    const own = hero.getBoundingClientRect();
    return { x: event.clientX - own.left, y: event.clientY - own.top };
  };
  hero.addEventListener("pointermove", (event) => {
    if (still.matches || !cols) return;
    pointer = locate(event);
    stir(pointer.x, pointer.y);
  });
  hero.addEventListener("pointerdown", (event) => {
    // Links and buttons keep their own click.
    if (still.matches || (event.target as Element).closest("a, button, label")) return;
    rings.push({ ...locate(event), born: last / 1000 });
  });
  const leave = () => { pointer = null; previous = null; };
  hero.addEventListener("pointerleave", leave);
  hero.addEventListener("pointercancel", leave);

  size();
  now.x = centreX;
  now.y = centreY;
  run();
}
