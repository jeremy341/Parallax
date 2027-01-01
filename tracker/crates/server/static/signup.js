// The signup stage: a flat field and the logo in big pixels, drawn on a small 2D canvas.
//
// The mark is brand/parallax-mark.svg, to its proportions: two rounded squares on a diagonal, and a third colour where
// they overlap. Front faces are flat and crisp; only the shallow extrusion behind them is dithered. It travels: it
// follows a "slot" element that the page's CSS moves, and a change of field colour spreads from whatever was pressed as
// a dithered wave. The two squares slide apart while it moves and settle back into the logo.
//
// No dependencies, and this file is the same in three places (desktop app, site, server). A test keeps them identical:
// apps/desktop/tests/signup-stage.test.mjs. Reduced motion draws still frames and nothing travels.

const INK = '#111111';
const DEEP = '#8f4312';
const ORANGE = '#d9702f';
const PAPER = '#fffaf6';

/** The flat fields a page can stand on. `clear` shows whatever is under the canvas. */
export const FIELDS = {
  orange: { color: ORANGE, mark: 'orange', stir: DEEP },
  ink: { color: '#17191d', mark: 'dark', stir: DEEP },
  light: { color: '#f5f3f1', mark: 'light', stir: ORANGE },
  night: { color: '#0f0e0e', mark: 'dark', stir: DEEP },
  clear: { color: null, mark: 'light', stir: DEEP }
};

// Each mark palette, for the three kinds of piece (0 the front square, 1 the back square, 2 where they overlap):
// a flat front colour, and the two colours its sides are dithered from, never the front itself, which would notch it.
const MARKS = {
  orange: [[PAPER, DEEP, ORANGE], [INK, DEEP, ORANGE], ['#935025', '#6b310c', DEEP]],
  light: [[ORANGE, DEEP, ORANGE], ['#17191d', '#77736f', '#a8a6a4'], ['#8a4a23', '#6b310c', DEEP]],
  dark: [['#e8854a', DEEP, '#e8854a'], ['#eef0f3', '#55565c', '#a8a9ae'], ['#f8cba9', DEEP, '#e8854a']]
};
// How much of the lighter side colour shows on the face below or above, and on the face at either end.
const SIDE_MIX = [0.3, 0.15];

// The logo's two squares around its centre, in logo units (34 by 34). `way` is which way each moves when they part;
// the later one is in front.
const SIDE = 25;
const ROUND = 6.5;
const SQUARES = [
  { x: -17, y: -17, way: -1 },
  { x: -8, y: -8, way: 1 }
];
// The extrusion stays shallow.
const clampX = (v) => Math.max(-0.8, Math.min(0.8, v));
const clampY = (v) => Math.max(-1.8, Math.min(1.8, v));

// Whether a point is on a square with rounded corners.
const on = (square, x, y) => {
  const { left, right, top, bottom, round } = square;
  if (x <= left || x >= right || y <= top || y >= bottom) return false;
  const dx = Math.max(left + round - x, 0, x - right + round);
  const dy = Math.max(top + round - y, 0, y - bottom + round);
  return dx * dx + dy * dy <= round * round;
};

let bayer = [[0]];
for (let size = 1; size < 8; size *= 2) {
  bayer = Array.from({ length: size * 2 }, (_, y) =>
    Array.from({ length: size * 2 }, (_, x) => 4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1])
  );
}
const LIMITS = Float32Array.from(bayer.flat(), (value) => (value + 0.5) / 64);
const limit = (col, row) => LIMITS[(row & 7) * 8 + (col & 7)];

// Canvas pixels are little-endian ABGR.
const pack = (hex) => {
  if (!hex) return 0;
  const v = parseInt(hex.slice(1), 16);
  return (0xff000000 | ((v & 0xff) << 16) | (v & 0xff00) | (v >> 16)) >>> 0;
};
const PACKED = Object.fromEntries(Object.entries(MARKS).map(([name, kinds]) => [name, kinds.map((colors) => colors.map(pack))]));
const field = (name) => {
  const f = FIELDS[name] ?? FIELDS.orange;
  // A clear field shows the page, so the mark takes the colours that read on the system's theme.
  const mark = f.color ? f.mark : (document.documentElement.dataset.appearance ?? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'));
  return { name, color: pack(f.color), mark: PACKED[mark], stir: pack(f.stir) };
};

// A fixed pseudo-random number for a cell, so the assembly looks the same on every frame.
const noise = (i, salt) => {
  const v = Math.sin(i * 12.9898 + salt * 78.233) * 43758.5453;
  return v - Math.floor(v);
};

const ASSEMBLE = 1.35;
const WAVE = 0.7;

/**
 * @param {HTMLElement} host fills the area and takes the pointer
 * @param {{ canvas: HTMLCanvasElement, slot?: Element | null, field?: string, leanX?: number, leanY?: number,
 *   intro?: boolean }} options `slot` is the element the mark sits in: 60 logo units wide. `leanX` and `leanY` are
 *   which way the extrusion falls, in logo units; both 0 is the flat logo.
 */
export function mountStage(host, options) {
  const canvas = options.canvas;
  const context = canvas.getContext('2d');
  const inert = { set() {}, ring() {}, celebrate() {}, destroy() {} };
  if (!context) return inert;

  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const forced = matchMedia('(forced-colors: active)');

  let cols = 0;
  let rows = 0;
  let cell = 5;
  let width = 0;
  let height = 0;
  let image;
  let pixels;
  let heat;
  let layer;
  let code;

  let slot = options.slot ?? null;
  let slotUnits = 60;
  let base = field(options.field ?? 'orange');
  let waves = [];
  let rings = [];
  let sparks = [];
  let snapAt = 0;

  // `spread` is how far each square has slid from its place, in logo units. It is only ever away from 0 in passing.
  const goal = { spread: 0, leanX: options.leanX ?? 0.4, leanY: options.leanY ?? 1.5 };
  const now = { x: 0, y: 0, unit: 0, spread: 0, leanX: goal.leanX, leanY: goal.leanY };
  const speed = { x: 0, y: 0, unit: 0, spread: 0, leanX: 0, leanY: 0 };
  let pulse = false;
  let pulsed = 0;
  let placed = false;
  let bouncy = 0;
  let born = options.intro === false ? -ASSEMBLE * 2 : null;
  let pointer = null;
  let previous = null;
  let warm = 0;
  let visible = true;
  let frame = 0;
  let last = 0;
  let dead = false;

  const clock = () => performance.now() / 1000;

  const size = () => {
    width = host.clientWidth;
    height = host.clientHeight;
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
    layer = new Uint8Array(cols * rows);
    code = new Uint8Array(cols * rows);
  };

  // Where the slot is now, in the host's own pixels. A hidden slot has no width, and then there is no mark.
  const place = () => {
    if (!slot) return null;
    const box = slot.getBoundingClientRect();
    if (!box.width) return null;
    const own = host.getBoundingClientRect();
    return { x: box.left - own.left + box.width / 2, y: box.top - own.top + box.height / 2, unit: box.width / slotUnits };
  };

  const spring = (key, target, stiffness, damping, dt) => {
    speed[key] += (stiffness * (target - now[key]) - damping * speed[key]) * dt;
    now[key] += speed[key] * dt;
  };

  const settle = (target) => {
    if (target) Object.assign(now, target);
    Object.assign(now, goal);
    for (const key in speed) speed[key] = 0;
    placed = !!target;
  };

  const step = (time, dt) => {
    const target = place();
    if (!target) {
      placed = false;
    } else if (!placed || still.matches) {
      settle(target);
    }
    if (still.matches) {
      settle(target);
      return;
    }
    // The extrusion falls away from the pointer, and drifts a little without one. A flat mark stays nearly flat.
    const loose = goal.leanX || goal.leanY ? 1 : 0.25;
    let leanX = goal.leanX + 0.12 * loose * Math.sin(time * 0.6);
    let leanY = goal.leanY + 0.2 * loose * Math.sin(time * 0.43);
    if (pointer && target) {
      leanX = goal.leanX - Math.max(-0.5, Math.min(0.5, ((pointer.x - now.x) / width) * 1.6)) * loose;
      leanY = goal.leanY - Math.max(-1, Math.min(1, ((pointer.y - now.y) / height) * 2.2)) * loose;
    }
    // Small fixed steps keep the springs stable when a frame is late.
    const parts = Math.max(1, Math.ceil(dt / 0.008));
    for (let i = 0; i < parts; i++) {
      const d = dt / parts;
      if (target) {
        spring('x', target.x, 90, 17, d);
        spring('y', target.y, 90, 17, d);
        spring('unit', target.unit, 90, 18, d);
      }
      spring('leanX', clampX(leanX), 70, 14, d);
      spring('leanY', clampY(leanY), 70, 14, d);
      spring('spread', goal.spread, bouncy > time ? 260 : 120, bouncy > time ? 13 : 17, d);
    }
  };

  // The two squares on the pixel grid: first both extrusions, then the flat fronts over them. Where the fronts overlap
  // takes the third colour, worked out here so it follows the squares as they part.
  const drawMark = () => {
    code.fill(0);
    if (!placed || now.unit <= 0) return;
    const unit = now.unit / cell;
    const originCol = Math.round(now.x / cell);
    const originRow = Math.round(now.y / cell);
    const ex = now.leanX * unit;
    const ey = now.leanY * unit;
    const squares = SQUARES.map((square) => {
      const x = square.x + square.way * now.spread;
      const y = square.y + square.way * now.spread;
      return {
        left: originCol + Math.round(x * unit),
        right: originCol + Math.round((x + SIDE) * unit),
        top: originRow + Math.round(y * unit),
        bottom: originRow + Math.round((y + SIDE) * unit),
        round: ROUND * unit
      };
    });
    const [back, front] = squares;
    // Steps of at most a cell along the extrusion, so no gap opens in a side.
    const steps = Math.max(1, Math.ceil(Math.max(Math.abs(ex), Math.abs(ey))));
    [1, 0].forEach((kind, i) => {
      const r = squares[i];
      const firstRow = Math.max(0, Math.floor(r.top + Math.min(0, ey)));
      const lastRow = Math.min(rows - 1, Math.ceil(r.bottom + Math.max(0, ey)));
      const firstCol = Math.max(0, Math.floor(r.left + Math.min(0, ex)));
      const lastCol = Math.min(cols - 1, Math.ceil(r.right + Math.max(0, ex)));
      for (let row = firstRow; row <= lastRow; row++) {
        for (let col = firstCol; col <= lastCol; col++) {
          const x = col + 0.5;
          const y = row + 0.5;
          for (let step = 1; step <= steps; step++) {
            if (!on(r, x - (ex * step) / steps, y - (ey * step) / steps)) continue;
            code[row * cols + col] = kind * 3 + (x > r.left && x < r.right ? 2 : 3);
            break;
          }
        }
      }
    });
    const top = Math.max(0, Math.min(back.top, front.top));
    const bottom = Math.min(rows, Math.max(back.bottom, front.bottom));
    const left = Math.max(0, Math.min(back.left, front.left));
    const right = Math.min(cols, Math.max(back.right, front.right));
    for (let row = top; row < bottom; row++) {
      for (let col = left; col < right; col++) {
        const behind = on(back, col + 0.5, row + 0.5);
        const ahead = on(front, col + 0.5, row + 0.5);
        if (behind || ahead) code[row * cols + col] = (behind && ahead ? 2 : ahead ? 0 : 1) * 3 + 1;
      }
    }
  };

  const ringRadius = (wave, time) => {
    const p = Math.min(1, (time - wave.born) / WAVE);
    return (1 - (1 - p) ** 3) * (wave.far + 90) - 45;
  };

  const compose = (time) => {
    // Which field each cell stands on: the base, or a wave that has reached it.
    const fields = [base, ...waves.map((w) => w.field)];
    if (!waves.length) {
      layer.fill(0);
      pixels.fill(base.color);
    } else {
      const radii = waves.map((w) => ringRadius(w, time));
      for (let row = 0, i = 0; row < rows; row++) {
        const y = (row + 0.5) * cell;
        for (let col = 0; col < cols; col++, i++) {
          const x = (col + 0.5) * cell;
          let top = 0;
          for (let w = 0; w < waves.length; w++) {
            const dx = x - waves[w].x;
            const dy = y - waves[w].y;
            const inner = (radii[w] - Math.sqrt(dx * dx + dy * dy)) / 90 + 0.5;
            if (inner > limit(col, row)) top = w + 1;
          }
          layer[i] = top;
          pixels[i] = fields[top].color;
        }
      }
    }

    // What the pointer stirred up.
    if (warm > 0.02) {
      for (let row = 0, i = 0; row < rows; row++) {
        for (let col = 0; col < cols; col++, i++) {
          const h = heat[i];
          if (h <= 0.02) continue;
          heat[i] = h * 0.91;
          if (h * 0.68 > limit(col, row)) pixels[i] = fields[layer[i]].stir;
        }
      }
    }

    rings = rings.filter((ring) => time - ring.born < 1.3);
    for (const ring of rings) {
      const age = Math.max(0, (time - ring.born) / 1.3);
      const radius = ring.from + (1 - (1 - age) ** 3) * (ring.reach - ring.from);
      const thick = (44 * (1 - age) + 8) * ring.weight;
      const strength = 0.95 * (1 - age);
      const top = Math.max(0, Math.floor((ring.y - radius - thick) / cell));
      const bottom = Math.min(rows - 1, Math.ceil((ring.y + radius + thick) / cell));
      const left = Math.max(0, Math.floor((ring.x - radius - thick) / cell));
      const right = Math.min(cols - 1, Math.ceil((ring.x + radius + thick) / cell));
      for (let row = top; row <= bottom; row++) {
        for (let col = left; col <= right; col++) {
          const near = 1 - Math.abs(Math.hypot((col + 0.5) * cell - ring.x, (row + 0.5) * cell - ring.y) - radius) / thick;
          const i = row * cols + col;
          if (near > 0 && near * strength > limit(col, row) && fields[layer[i]].color) pixels[i] = fields[layer[i]].stir;
        }
      }
    }

    // The mark, in the palette of the field under each cell. While assembling, each cell is a dot flying in.
    const age = born === null ? 0 : time - born;
    const assembling = !still.matches && age < ASSEMBLE;
    if (placed) {
      for (let row = 0, i = 0; row < rows; row++) {
        for (let col = 0; col < cols; col++, i++) {
          const what = code[i];
          if (!what) continue;
          let toCol = col;
          let toRow = row;
          if (assembling) {
            const p = Math.max(0, Math.min(1, (age - noise(i, 1) * 0.45) / (ASSEMBLE - 0.45)));
            if (noise(i, 4) * 0.25 > age) continue;
            const away = (1 - p) ** 3;
            const angle = noise(i, 2) * Math.PI * 2 + away * 2.4;
            const far = (12 + noise(i, 3) * 70) * away;
            toCol = Math.round(col + Math.cos(angle) * far);
            toRow = Math.round(row + Math.sin(angle) * far);
            if (toCol < 0 || toRow < 0 || toCol >= cols || toRow >= rows) continue;
          }
          const to = toRow * cols + toCol;
          const [front, dark, lit] = fields[layer[to]].mark[((what - 1) / 3) | 0];
          const face = (what - 1) % 3;
          pixels[to] = face === 0 ? front : SIDE_MIX[face - 1] > limit(col, row) ? lit : dark;
        }
      }
    }

    sparks = sparks.filter((s) => time - s.born < s.life);
    for (const s of sparks) {
      const t = time - s.born;
      const eased = (1 - Math.exp(-t * 3.2)) / 3.2;
      const col = Math.floor((s.x + s.vx * eased) / cell);
      const row = Math.floor((s.y + s.vy * eased + 160 * t * t) / cell);
      const side = 1 - t / s.life > 0.45 ? 2 : 1;
      for (let dy = 0; dy < side; dy++) {
        for (let dx = 0; dx < side; dx++) {
          if (col + dx >= 0 && col + dx < cols && row + dy >= 0 && row + dy < rows) pixels[(row + dy) * cols + col + dx] = s.color;
        }
      }
    }
  };

  const paint = (time, dt) => {
    if (!cols) return;
    step(time, dt);
    if (waves.length) {
      // A finished wave is the field now, and everything under it is gone.
      for (let i = waves.length - 1; i >= 0; i--) {
        if (time - waves[i].born >= WAVE) {
          base = waves[i].field;
          waves = waves.slice(i + 1);
          break;
        }
      }
    }
    if (snapAt && time >= snapAt) {
      snapAt = 0;
      goal.spread = 0;
      burst(time);
    }
    // Waiting on something: a ring leaves the mark now and then, without pulling it apart.
    if (pulse && placed && !still.matches && time - pulsed > 2.2) {
      pulsed = time;
      // It stays close to the mark: one that swept the page would cross the words every time.
      rings.push({ x: now.x, y: now.y, born: time, from: now.unit * 29, reach: now.unit * 40, weight: 0.4 });
    }
    drawMark();
    compose(time);
    context.putImageData(image, 0, 0);
  };

  const busy = (time) =>
    waves.length || rings.length || sparks.length || snapAt || warm > 0.02 || born === null || time - born < ASSEMBLE ||
    Math.abs(speed.x) + Math.abs(speed.y) > 4 || Math.abs(speed.spread) > 0.3 || Math.abs(speed.unit) > 0.05;

  const tick = (stamp) => {
    frame = 0;
    if (dead) return;
    const time = stamp / 1000;
    if (born === null) born = time;
    const moving = visible && !document.hidden && !still.matches && !forced.matches;
    // Full rate while something travels, half while it only drifts.
    if (!moving || busy(time) || stamp - last >= 32) {
      const dt = last ? Math.min(0.05, (stamp - last) / 1000) : 0.016;
      last = stamp;
      if (warm > 0.02) warm *= 0.91;
      paint(time, dt);
    }
    if (moving) frame = requestAnimationFrame(tick);
  };

  const wake = () => {
    if (!frame && !dead) frame = requestAnimationFrame(tick);
  };

  const local = (origin) => {
    const own = host.getBoundingClientRect();
    if (origin && typeof origin.getBoundingClientRect === 'function') {
      const box = origin.getBoundingClientRect();
      return { x: box.left - own.left + box.width / 2, y: box.top - own.top + box.height / 2 };
    }
    if (origin && typeof origin.x === 'number') return { x: origin.x - own.left, y: origin.y - own.top };
    return placed ? { x: now.x, y: now.y } : { x: width / 2, y: height / 2 };
  };

  const ringAt = (x, y, time) => rings.push({ x, y, born: time, from: 0, reach: Math.max(width, height) * 0.6, weight: 1 });

  const burst = (time) => {
    if (!placed) return;
    ringAt(now.x, now.y, time);
    ringAt(now.x, now.y, time + 0.14);
    const colors = [pack(PAPER), pack(PAPER), pack(INK), pack(DEEP), pack(base.name === 'orange' ? PAPER : ORANGE)];
    for (let i = 0; i < 150; i++) {
      const angle = noise(i, 7) * Math.PI * 2;
      const force = 260 + noise(i, 8) * 900;
      sparks.push({
        x: now.x + (noise(i, 9) - 0.5) * now.unit * 32,
        y: now.y + (noise(i, 10) - 0.5) * now.unit * 32,
        vx: Math.cos(angle) * force,
        vy: Math.sin(angle) * force - 160,
        born: time,
        life: 0.7 + noise(i, 11) * 0.8,
        color: colors[i % colors.length]
      });
    }
  };

  const stir = (x, y) => {
    const radius = 8;
    const from = previous ?? { x, y };
    const steps = Math.max(1, Math.ceil(Math.hypot(x - from.x, y - from.y) / (cell * 3)));
    for (let s = 1; s <= steps; s++) {
      const cx = (from.x + ((x - from.x) * s) / steps) / cell;
      const cy = (from.y + ((y - from.y) * s) / steps) / cell;
      for (let row = Math.max(0, Math.floor(cy - radius)); row <= Math.min(rows - 1, cy + radius); row++) {
        for (let col = Math.max(0, Math.floor(cx - radius)); col <= Math.min(cols - 1, cx + radius); col++) {
          const value = 0.85 * (1 - Math.hypot(col - cx, row - cy) / radius);
          const i = row * cols + col;
          if (value > heat[i]) heat[i] = value;
        }
      }
    }
    warm = 1;
    previous = { x, y };
  };

  const move = (event) => {
    if (still.matches || !cols) return;
    pointer = local({ x: event.clientX, y: event.clientY });
    stir(pointer.x, pointer.y);
  };
  const press = (event) => {
    // Controls keep their own press.
    if (still.matches || !cols || event.target.closest('a, button, input, label, summary, select, textarea, [data-quiet]')) return;
    const at = local({ x: event.clientX, y: event.clientY });
    ringAt(at.x, at.y, clock());
    wake();
  };
  const leave = () => {
    pointer = null;
    previous = null;
  };
  // A still picture has to be redrawn when the page moves under it.
  const scrolled = () => {
    if (still.matches) wake();
  };

  host.addEventListener('pointermove', move);
  host.addEventListener('pointerdown', press);
  host.addEventListener('pointerleave', leave);
  host.addEventListener('pointercancel', leave);
  document.addEventListener('scroll', scrolled, true);
  document.addEventListener('visibilitychange', wake);
  still.addEventListener('change', wake);
  const resized = new ResizeObserver(() => {
    size();
    if (cols && !dead) {
      // Resizing clears the canvas, so draw again before the browser paints.
      paint(clock(), 0.016);
      wake();
    }
  });
  resized.observe(host);
  const seen = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    if (visible) wake();
  });
  seen.observe(canvas);

  size();
  wake();

  return {
    /**
     * Change what is shown. A new `field` spreads as a wave from `origin` (an element or a point in client pixels).
     * `travel` slides the squares apart for a moment, as when the mark is sent somewhere else. `pulse` is for waiting.
     * @param {{ field?: string, slot?: Element | null, units?: number, leanX?: number, leanY?: number,
     *   travel?: boolean, pulse?: boolean, origin?: Element | { x: number, y: number } | null }} next
     */
    set(next) {
      if (next.slot !== undefined) slot = next.slot;
      if (next.units !== undefined) slotUnits = next.units;
      if (next.leanX !== undefined) goal.leanX = next.leanX;
      if (next.leanY !== undefined) goal.leanY = next.leanY;
      if (next.pulse !== undefined) pulse = next.pulse;
      if (next.travel && !still.matches) speed.spread += 60;
      if (next.field !== undefined && next.field !== (waves.at(-1)?.field ?? base).name) {
        const to = field(next.field);
        if (still.matches || !cols) {
          base = to;
          waves = [];
        } else {
          const at = local(next.origin);
          const far = Math.hypot(Math.max(at.x, width - at.x), Math.max(at.y, height - at.y));
          waves = [...waves.slice(-2), { field: to, x: at.x, y: at.y, far, born: clock() }];
        }
      }
      wake();
    },
    ring(origin) {
      if (still.matches || !cols) return;
      const at = local(origin);
      ringAt(at.x, at.y, clock());
      wake();
    },
    /** The squares draw apart, snap back into the logo and burst. */
    celebrate() {
      goal.leanX = 0;
      goal.leanY = 0;
      pulse = false;
      if (!still.matches) {
        const time = clock();
        goal.spread = 6;
        bouncy = time + 1.2;
        snapAt = time + 0.26;
      }
      wake();
    },
    destroy() {
      dead = true;
      cancelAnimationFrame(frame);
      resized.disconnect();
      seen.disconnect();
      host.removeEventListener('pointermove', move);
      host.removeEventListener('pointerdown', press);
      host.removeEventListener('pointerleave', leave);
      host.removeEventListener('pointercancel', leave);
      document.removeEventListener('scroll', scrolled, true);
      document.removeEventListener('visibilitychange', wake);
      still.removeEventListener('change', wake);
    }
  };
}

// The server's pages have no framework: they mark the host and the slot, and this mounts itself.
const auto = typeof document === 'undefined' ? null : document.querySelector('[data-stage]');
if (auto) {
  const canvas = auto.querySelector('canvas');
  const slot = auto.querySelector('[data-stage-slot]');
  const stage = mountStage(auto, { canvas, slot, field: auto.dataset.field });
  auto.setAttribute('data-drawn', '');
  if (auto.hasAttribute('data-pulse')) stage.set({ pulse: true });
  if (auto.hasAttribute('data-celebrate')) setTimeout(() => stage.celebrate(), 900);
  // Pointing at the way forward turns the mark flat on, and pressing it sends a ring from there.
  for (const go of auto.querySelectorAll('[data-align]')) {
    const flat = () => stage.set({ leanX: 0, leanY: 0 });
    const lean = () => stage.set({ leanX: 0.4, leanY: 1.5 });
    go.addEventListener('pointerenter', flat);
    go.addEventListener('pointerleave', lean);
    go.addEventListener('focus', flat);
    go.addEventListener('blur', lean);
    go.addEventListener('click', () => stage.ring(go));
  }
}
