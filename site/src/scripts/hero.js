// The hero: the word "Parallax" drawn in shade blocks, twice: the machine's view and the person's view.
// Dark theme: the views are light, they add up, and where they agree they make white.
// Light theme: the views are inks, they multiply on paper, and where they agree they overprint to deep blue.
// The viewpoint follows the pointer only when it is over or near the word; otherwise it drifts slowly.

const hero = document.getElementById("hero");
const cv = document.getElementById("art");
const ctx = cv.getContext("2d");
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
const root = document.documentElement;

const FACE = "400 {size}px 'Archivo Black', 'Arial Black', Impact, sans-serif";
const NEAR = 180;           // px: how close the pointer must be to the word to steer the views
const SPLIT = 34;           // px: how far apart the two views get at the extremes
const MAX_WORD = 1200;      // px

// The word is drawn in shade blocks (the light, medium, dark and full block of a terminal), as filled rectangles with four levels of
// opacity, so it looks the same on every system and does not depend on a font having the block characters.
const LEVELS = [0.28, 0.52, 0.76, 1];

let W = 0, H = 0, dpr = 1, CW = 6, CH = 10;
let cells = [], box = [0, 0, 0, 0];
let mx = -9999, my = -9999, px = 0.5, inf = 0, idle = 0, snap = 0, snapT = 0, last = 0;
let colors = { bg: "#111214", a: "#26c6f0", b: "#ff3d9a", dark: true };

const faceSpec = (size) => FACE.replace("{size}", size);

function readColors() {
  const cs = getComputedStyle(root);
  colors = {
    bg: cs.getPropertyValue("--bg").trim(),
    a: cs.getPropertyValue("--view-machine").trim(),
    b: cs.getPropertyValue("--view-person").trim(),
    dark: root.dataset.theme !== "light",
  };
}

function build() {
  readColors();
  dpr = Math.min(window.devicePixelRatio || 1, 2);
  W = hero.clientWidth; H = hero.clientHeight;
  cv.width = W * dpr; cv.height = H * dpr;
  const narrow = W < 700;                       // phones: the word is set on three lines so it can be bigger
  CW = Math.max(4, Math.round(Math.min(W, MAX_WORD / 0.8) / (narrow ? 92 : 230))); CH = Math.round(CW * 1.65);
  const cols = Math.floor(W / CW), rows = Math.floor(H / CH);

  // the word in real pixels, softened, then averaged down to one value per character cell
  const big = document.createElement("canvas"); big.width = W; big.height = H;
  const g = big.getContext("2d");
  const track = (size) => { g.letterSpacing = `${size * 0.055}px`; };   // open the letters up so "ll" and "ax" do not fuse
  const lines = narrow ? ["Par", "all", "ax"] : ["Parallax"];
  let fs = 200;
  g.font = faceSpec(fs); track(fs);
  const widest = Math.max(...lines.map((l) => g.measureText(l).width));
  const target = narrow ? W * 0.88 : Math.min(W * 0.8, MAX_WORD);
  fs = fs * target / widest;
  if (narrow) fs = Math.min(fs, H * 0.165);
  g.font = faceSpec(fs); track(fs);
  g.textAlign = "center"; g.textBaseline = "alphabetic"; g.fillStyle = "#fff";
  g.filter = `blur(${CW * (narrow ? 0.2 : 0.45)}px)`;
  const lh = fs * 0.95;
  lines.forEach((l, i) => g.fillText(l, W / 2, H * (narrow ? 0.38 : 0.42) + fs * 0.35 - (lh * (lines.length - 1)) / 2 + i * lh));
  const mk = document.createElement("canvas"); mk.width = cols; mk.height = rows;
  const g2 = mk.getContext("2d", { willReadFrequently: true });
  g2.imageSmoothingEnabled = true; g2.imageSmoothingQuality = "high";
  g2.drawImage(big, 0, 0, cols * CW, rows * CH, 0, 0, cols, rows);
  const d = g2.getImageData(0, 0, cols, rows).data;

  cells = [];
  let bx0 = 1e9, bx1 = 0, by0 = 1e9, by1 = 0;
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
    const v = Math.pow(d[(y * cols + x) * 4] / 255, 1.25);
    if (v <= 0.09) continue;
    cells.push([x * CW, y * CH, Math.min(3, Math.floor(v * 3.99))]);
    bx0 = Math.min(bx0, x * CW); bx1 = Math.max(bx1, x * CW + CW);
    by0 = Math.min(by0, y * CH); by1 = Math.max(by1, y * CH + CH);
  }
  box = [bx0, by0, bx1, by1];
  draw();
}

const distToWord = () => Math.hypot(Math.max(box[0] - mx, 0, mx - box[2]), Math.max(box[1] - my, 0, my - box[3]));

function draw() {
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.globalCompositeOperation = "source-over";
  ctx.fillStyle = colors.bg; ctx.fillRect(0, 0, W, H);
  ctx.textBaseline = "top";
  const sh = idle * (1 - inf) + (px - 0.5) * 2 * inf;   // -1..1 viewpoint
  const dx = sh * SPLIT * (1 - snap);

  ctx.globalCompositeOperation = colors.dark ? "lighter" : "multiply";
  const paint = (color, shift) => {
    ctx.fillStyle = color;
    for (let lv = 0; lv < 4; lv++) {
      ctx.globalAlpha = LEVELS[lv];
      for (const c of cells) if (c[2] === lv) ctx.fillRect(c[0] + shift, c[1], CW, CH);
    }
    ctx.globalAlpha = 1;
  };
  paint(colors.a, -Math.round(dx / 2));
  paint(colors.b, Math.round(dx / 2));
  ctx.globalCompositeOperation = "source-over";
}

function frame(t) {
  const dt = t - last; last = t;
  idle = 0.22 * Math.sin(t / 2600);
  inf += (Math.max(0, 1 - distToWord() / NEAR) - inf) * 0.12;
  if (snapT > 0) { snapT -= dt; snap = snapT > 0 ? Math.sin(Math.min(1, snapT / 900) * Math.PI) : 0; }
  draw(); requestAnimationFrame(frame);
}

hero.addEventListener("pointerdown", () => { snapT = 900; });
hero.addEventListener("pointermove", (e) => {
  const r = hero.getBoundingClientRect();
  mx = e.clientX - r.left; my = e.clientY - r.top; px = mx / r.width;
  if (reduce) { inf = Math.max(0, 1 - distToWord() / NEAR); draw(); }
});
hero.addEventListener("pointerleave", () => { mx = my = -9999; if (reduce) { inf = 0; draw(); } });
addEventListener("resize", build);
addEventListener("themechange", () => { readColors(); draw(); });

const ready = document.fonts
  ? Promise.all([document.fonts.load(faceSpec(100), "Parallax"), document.fonts.load("500 12px 'Geist Mono'", ".:@")])
  : Promise.resolve();
ready.then(() => {
  build();
  if (reduce) { idle = 0.3; draw(); } else requestAnimationFrame(frame);
});
