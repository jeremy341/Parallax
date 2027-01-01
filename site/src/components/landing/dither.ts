// The home hero, drawn in big pixels with an ordered (Bayer) dither. The logo is two rounded slabs in 3D at different
// depths, so moving the viewpoint (pointer or scroll) shifts one against the other: real parallax. Where their faces
// cross on screen takes a third colour, and that shape changes with the viewpoint.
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
  const ramps = { paper: [DEEP, ORANGE, PAPER], ink: [INK, DEEP, ORANGE], both: [INK, DEEP, ORANGE] };
  // Brightness of each side before the light: front, top, bottom, left, right.
  const tones = { paper: [0.99, 0.74, 0.05, 0.14, 0.04], ink: [0.0, 0.62, 0.2, 0.46, 0.34] };

  // The logo's two squares around its centre, in logo units. `z` is how near each stands, `way` which way it parts.
  const SIDE = 26;
  const ROUND = 7;
  const squares = [
    { x: -18, y: -18, z: -7, way: -1, kind: "ink" },
    { x: -8, y: -8, z: 2, way: 1, kind: "paper" },
  ] as const;
  const DEPTH = 9;
  const CAMERA = 150;

  // A square's outline, clockwise from its top left corner: each corner as a few straight steps.
  const STEPS = 5;
  const outline: [number, number][] = [
    [ROUND, ROUND, Math.PI],
    [SIDE - ROUND, ROUND, Math.PI * 1.5],
    [SIDE - ROUND, SIDE - ROUND, 0],
    [ROUND, SIDE - ROUND, Math.PI * 0.5],
  ].flatMap(([cx, cy, from]) =>
    Array.from({ length: STEPS + 1 }, (_, i): [number, number] => {
      const angle = from + (i / STEPS) * Math.PI * 0.5;
      return [cx + ROUND * Math.cos(angle), cy + ROUND * Math.sin(angle)];
    }));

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

  // Current values ease towards their targets. yaw and pitch are the viewpoint: from this side the back square's depth
  // carries it away from the front one, so the two never close up into one shape.
  const now = { yaw: 0.42, pitch: -0.26, x: 0, y: 0, scroll: 0 };
  let pointer: { x: number; y: number } | null = null;
  let previous: { x: number; y: number } | null = null;
  let rings: { x: number; y: number; born: number }[] = [];
  let began = 0;

  type Point = [number, number];
  // A convex shape, cell by cell.
  const fill = (shape: Point[], paint: (col: number, row: number, x: number, y: number) => void) => {
    const xs = shape.map((p) => p[0]);
    const ys = shape.map((p) => p[1]);
    const right = Math.min(cols - 1, Math.ceil(Math.max(...xs) / cell));
    const bottom = Math.min(rows - 1, Math.ceil(Math.max(...ys) / cell));
    for (let row = Math.max(0, Math.floor(Math.min(...ys) / cell)); row <= bottom; row++) {
      const y = (row + 0.5) * cell;
      for (let col = Math.max(0, Math.floor(Math.min(...xs) / cell)); col <= right; col++) {
        const x = (col + 0.5) * cell;
        let turn = 0;
        let inside = true;
        for (let e = 0; e < shape.length && inside; e++) {
          const [ax, ay] = shape[e];
          const [bx, by] = shape[(e + 1) % shape.length];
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

  // Which cells the back square's front covers, so the front square can tell where the two cross.
  let under: Uint8Array = new Uint8Array(0);

  // The mark: each square's outline turned to the viewpoint, then its visible sides, the back square first.
  const drawMark = (time: number, appear: number) => {
    const cy = Math.cos(now.yaw), sy = Math.sin(now.yaw);
    const cp = Math.cos(now.pitch), sp = Math.sin(now.pitch);
    const turn = (x: number, y: number, z: number) => {
      const z1 = -x * sy + z * cy;
      return [x * cy + z * sy, y * cp - z1 * sp, y * sp + z1 * cp];
    };
    // Scrolling pulls the squares apart, in depth and along their diagonal.
    const spread = now.scroll * 6;

    // Light comes from where the pointer is.
    const lightX = (now.x - centreX) / Math.max(1, width);
    const lightY = (now.y - centreY) / Math.max(1, height);
    const length = Math.hypot(lightX * 2, lightY * 2, 0.8);
    const light = [(lightX * 2) / length, (lightY * 2) / length, 0.8 / length];

    const reach = unit * 30;
    // A band of light crosses the slabs every few seconds.
    const sweep = still.matches ? -1e4 : ((time * 0.22) % 1) * (width + height * 2) * 1.2;
    if (under.length !== cols * rows) under = new Uint8Array(cols * rows);
    under.fill(0);

    for (const square of squares) {
      const x = square.x + square.way * spread * 0.5;
      const y = square.y + square.way * spread * 0.35;
      const z = square.z + square.way * spread;
      const near = outline.map(([px, py]) => turn(x + px, y + py, z + DEPTH));
      const far = outline.map(([px, py]) => turn(x + px, y + py, z));
      const project = ([px, py, pz]: number[]): Point => {
        const scale = (CAMERA / (CAMERA - pz)) * unit;
        return [centreX + px * scale, centreY + py * scale];
      };
      const tone = tones[square.kind];

      const faces: { shape: Point[]; depth: number; level: number; front: boolean }[] = [];
      const add = (corners: number[][], normal: number[], base: number, front: boolean) => {
        const facing = turn(normal[0], normal[1], normal[2]);
        const middle = [0, 1, 2].map((axis) => corners.reduce((sum, c) => sum + c[axis], 0) / corners.length);
        if (-facing[0] * middle[0] - facing[1] * middle[1] + facing[2] * (CAMERA - middle[2]) <= 0) return;
        const lit = facing[0] * light[0] + facing[1] * light[1] + facing[2] * light[2];
        faces.push({ shape: corners.map(project), depth: middle[2], level: base + (front ? 0 : 0.2 * (lit - 0.25)), front });
      };
      add(near, [0, 0, 1], tone[0], true);
      outline.forEach(([ax, ay], i) => {
        const j = (i + 1) % outline.length;
        const [bx, by] = outline[j];
        const run = Math.hypot(bx - ax, by - ay);
        if (run < 0.01) return;
        // Outwards from the edge. A rounded corner blends the two sides it joins.
        const nx = (by - ay) / run;
        const ny = -(bx - ax) / run;
        const base = tone[ny < 0 ? 1 : 2] * ny * ny + tone[nx < 0 ? 3 : 4] * nx * nx;
        add([near[i], near[j], far[j], far[i]], [nx, ny, 0], base, false);
      });
      faces.sort((a, b) => a.depth - b.depth);

      for (const { shape, level, front } of faces) {
        fill(shape, (col, row, px, py) => {
          if (appear < 1 && limit(col + 3, row + 5) > appear) return;
          const at = row * cols + col;
          if (front && square.way < 0) under[at] = 1;
          const both = front && square.way > 0 && under[at] === 1;
          const kind = both ? "both" : square.kind;
          const ramp = ramps[kind];
          const glow = Math.max(0, 1 - Math.hypot(px - now.x, py - now.y) / reach);
          const band = Math.max(0, 1 - Math.abs(px + py * 0.8 - sweep) / (unit * 7));
          let value = level + glow * (front ? 0.2 : 0.12) + band * 0.16;
          // Front faces fade a little away from the light, so the dither shows without turning to noise.
          if (front && kind === "paper") value -= (1 - glow) * 0.08;
          if (kind === "ink" && front) value = glow * 0.2 + band * 0.22;
          if (both) value = 0.5 + glow * 0.18 + band * 0.18;
          const step = Math.max(0, Math.min(0.999, value)) * (ramp.length - 1);
          const low = Math.floor(step);
          pixels[at] = step - low > limit(col, row) ? ramp[low + 1] : ramp[low];
        });
      }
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
      ? { yaw: 0.25 + Math.max(-0.45, Math.min(0.45, ((pointer.x - centreX) / width) * 1.5)), pitch: -0.22 + Math.max(-0.25, Math.min(0.25, ((centreY - pointer.y) / height) * 1.1)), x: pointer.x, y: pointer.y }
      : { yaw: 0.42 + 0.2 * Math.sin(time * 0.6), pitch: -0.26 + 0.12 * Math.sin(time * 0.43), x: centreX + unit * 24 * Math.cos(time * 0.5), y: centreY + unit * 14 * Math.sin(time * 0.7) };
    const scroll = Math.min(1, window.scrollY / (height * 0.6));
    now.yaw += (goal.yaw - now.yaw) * 0.11;
    now.pitch += (goal.pitch - now.pitch) * 0.11;
    now.x += (goal.x - now.x) * 0.16;
    now.y += (goal.y - now.y) * 0.16;
    now.scroll += (scroll - now.scroll) * 0.2;
    draw(time);
  };

  const rest = () => {
    Object.assign(now, { yaw: 0.42, pitch: -0.26, x: centreX - unit * 10, y: centreY - unit * 12, scroll: 0 });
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
  const recolour = () => { readGround(); draw(last / 1000); };
  darkness.addEventListener("change", recolour);
  addEventListener("parallax:appearance", recolour);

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
