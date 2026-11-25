// The dithered edge between the hero and the page below it.
// Ordered (Bayer 4x4) dithering: each cell is compared with a fixed threshold, so a smooth fade becomes a crisp pixel pattern.
// The page's surface colour rises into the hero as a ragged skyline. A few cyan and magenta cells sit in the fade: the two views.

const cv = document.getElementById("dither");
if (cv) {
  const ctx = cv.getContext("2d");
  const root = document.documentElement;
  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  const CELL = 6;          // px per dither cell

  const hash = (x, y) => { const n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453; return n - Math.floor(n); };
  const skyline = (x) => 0.5 * Math.sin(x * 0.11) + 0.3 * Math.sin(x * 0.043 + 1.7) + 0.2 * Math.sin(x * 0.29 + 4.2);

  function draw() {
    const cs = getComputedStyle(root);
    const surface = cs.getPropertyValue("--surface").trim();
    const a = cs.getPropertyValue("--view-machine").trim();
    const b = cs.getPropertyValue("--view-person").trim();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = cv.clientWidth, h = cv.clientHeight;
    cv.width = w * dpr; cv.height = h * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const cols = Math.ceil(w / CELL), rows = Math.ceil(h / CELL);
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        const t = (y + 0.5) / rows;                                   // 0 at the top, 1 at the bottom
        const level = Math.min(1, Math.max(0, t * 1.35 - 0.12 + 0.22 * skyline(x)));
        const threshold = (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;
        if (level > threshold) { ctx.fillStyle = surface; ctx.fillRect(x * CELL, y * CELL, CELL, CELL); }
        else if (w >= 700 && t > 0.35 && hash(x, y) < 0.02) { ctx.fillStyle = hash(y, x) < 0.5 ? a : b; ctx.fillRect(x * CELL, y * CELL, CELL, CELL); }
      }
    }
  }

  addEventListener("resize", draw);
  addEventListener("themechange", draw);
  draw();
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(draw);
}
