// What the sections below the hero do when touched. Everything is complete in the HTML; this makes it respond.
// Mouse, touch and keyboard all work, and under reduced motion nothing moves by itself.
const still = matchMedia("(prefers-reduced-motion: reduce)");
const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

// The hour: paint what you did, switch the agent on and off, and the totals follow the rule.
const hour = document.querySelector<HTMLElement>("[data-hour]");
if (hour) {
  const names: Record<string, string> = { type: "typing", read: "reading", edit: "editing", away: "away" };
  // One prompt earns at most 10 minutes and one reply at most 20, so a longer run of either stops counting.
  const caps: Record<string, number> = { type: 2, read: 4 };
  const you = [...hour.querySelectorAll<HTMLButtonElement>("[data-you]")];
  const agent = [...hour.querySelectorAll<HTMLButtonElement>("[data-agent]")];
  const foot = hour.querySelector<HTMLElement>("[data-cap]")!;
  const note = foot.textContent!;
  const brush = () => hour.querySelector<HTMLInputElement>('input[name="brush"]:checked')!.value;

  const render = () => {
    let previous = "";
    let run = 0;
    let counted = 0;
    let capped = "";
    you.forEach((cell, i) => {
      const kind = cell.dataset.you!;
      run = kind === previous ? run + 1 : 1;
      previous = kind;
      const over = run > (caps[kind] ?? Infinity);
      const counts = kind !== "away" && !over;
      if (over) capped = kind;
      if (counts) counted += 5;
      cell.toggleAttribute("data-counted", counts);
      cell.toggleAttribute("data-capped", over);
      cell.firstElementChild!.textContent = over ? "cap" : kind === "away" ? "" : names[kind];
      cell.setAttribute("aria-label", `Minutes ${i * 5} to ${i * 5 + 5}: ${names[kind]}, ${over ? "past the cap, not counted" : counts ? "counted" : "not counted"}`);
    });
    for (const cell of agent) cell.setAttribute("aria-pressed", String(cell.dataset.agent === "on"));
    hour.querySelector("[data-counted-total]")!.textContent = String(counted);
    hour.querySelector("[data-ran-total]")!.textContent = String(agent.filter((cell) => cell.dataset.agent === "on").length * 5);
    const message = capped === "type" ? "One prompt earns at most 10 minutes, so the rest of that stretch is not counted."
      : capped === "read" ? "One reply earns at most 20 minutes, so the rest of that stretch is not counted."
      : note;
    if (foot.textContent !== message) foot.textContent = message;
  };

  // What a touch on this block should lay down: the chosen activity, or take it away again.
  const wanted = (cell: HTMLElement) =>
    cell.dataset.agent ? (cell.dataset.agent === "on" ? "off" : "on") : cell.dataset.you === brush() ? "away" : brush();
  const lay = (cell: HTMLElement, value: string) => {
    cell.dataset[cell.dataset.agent ? "agent" : "you"] = value;
    render();
  };

  let drag: { from: HTMLElement; x: number; y: number; value: string; painting: boolean } | null = null;
  let dragged = false;
  const list = hour.querySelector<HTMLElement>(".hour")!;
  list.addEventListener("pointerdown", (event) => {
    const cell = (event.target as Element).closest<HTMLElement>("button");
    dragged = false;
    if (cell) drag = { from: cell, x: event.clientX, y: event.clientY, value: wanted(cell), painting: false };
  });
  list.addEventListener("pointermove", (event) => {
    if (!drag) return;
    if (!drag.painting) {
      const across = Math.abs(event.clientX - drag.x);
      const down = Math.abs(event.clientY - drag.y);
      if (Math.hypot(across, down) < 8) return;
      // A finger moving up or down is scrolling the page, not painting.
      if (event.pointerType === "touch" && down >= across) { drag = null; return; }
      drag.painting = dragged = true;
      lay(drag.from, drag.value);
    }
    const over = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("button");
    if (over && list.contains(over) && !!over.dataset.agent === !!drag.from.dataset.agent) lay(over, drag.value);
  });
  const drop = () => { drag = null; };
  addEventListener("pointerup", drop);
  list.addEventListener("pointercancel", drop);
  // A tap or a key press. A finished drag also ends in a click, which is ignored.
  list.addEventListener("click", (event) => {
    const cell = (event.target as Element).closest<HTMLElement>("button");
    if (cell && !(dragged && event.detail)) lay(cell, wanted(cell));
  });
  // Arrow keys move along a lane, so the whole hour is two tab stops.
  list.addEventListener("keydown", (event) => {
    const cell = event.target as HTMLButtonElement;
    const lane = cell.dataset.agent ? agent : you;
    const at = lane.indexOf(cell);
    const to = event.key === "ArrowRight" ? at + 1 : event.key === "ArrowLeft" ? at - 1 : event.key === "Home" ? 0 : event.key === "End" ? 11 : null;
    if (to === null || at < 0) return;
    event.preventDefault();
    const next = lane[clamp(to, 0, lane.length - 1)];
    cell.tabIndex = -1;
    next.tabIndex = 0;
    next.focus();
  });
  hour.querySelectorAll('input[name="brush"]').forEach((input) => input.addEventListener("change", render));

  // Pick a tool and the agent in the totals takes its name.
  const tools = [...hour.querySelectorAll<HTMLButtonElement>("[data-tool]")];
  for (const tool of tools) {
    tool.addEventListener("click", () => {
      const on = tool.getAttribute("aria-pressed") !== "true";
      for (const other of tools) other.setAttribute("aria-pressed", String(on && other === tool));
      hour.querySelector("[data-agent-name]")!.textContent = on ? `of ${tool.textContent}` : "agent";
    });
  }
}

// The day: a handle lays the two views over each other or pulls them apart, and any half hour can be read.
const day = document.querySelector<HTMLElement>("[data-day]");
if (day) {
  const chart = day.querySelector<HTMLElement>(".day-columns")!;
  const handle = day.querySelector<HTMLInputElement>('input[type="range"]')!;
  const readout = day.querySelector<HTMLElement>(".day-readout")!;
  const columns = [...chart.children] as HTMLElement[];
  const apart = () => day.style.setProperty("--apart", String(Number(handle.value) / 100));

  let chosen: number | null = null;
  const choose = (next: number | null) => {
    if (chosen !== null) columns[chosen].removeAttribute("data-on");
    chosen = next;
    if (next !== null) columns[next].setAttribute("data-on", "");
    const text = next === null ? readout.dataset.hint! : columns[next].dataset.readout!;
    readout.textContent = text;
    chart.setAttribute("aria-valuenow", String((next ?? 0) + 1));
    chart.setAttribute("aria-valuetext", text);
  };
  const read = (event: PointerEvent) => {
    const box = chart.getBoundingClientRect();
    choose(clamp(Math.floor(((event.clientX - box.left) / box.width) * columns.length), 0, columns.length - 1));
  };
  chart.addEventListener("pointerdown", read);
  chart.addEventListener("pointermove", read);
  chart.addEventListener("keydown", (event) => {
    const last = columns.length - 1;
    const next = event.key === "ArrowRight" || event.key === "ArrowUp" ? (chosen === null ? 0 : Math.min(last, chosen + 1))
      : event.key === "ArrowLeft" || event.key === "ArrowDown" ? (chosen === null ? last : Math.max(0, chosen - 1))
      : event.key === "Home" ? 0 : event.key === "End" ? last : null;
    if (event.key === "Escape") choose(null);
    if (next === null) return;
    event.preventDefault();
    choose(next);
  });

  // On arrival the views start together and part once, to show what the handle does. A touch stops it.
  let parting = !still.matches;
  handle.addEventListener("input", () => { parting = false; apart(); });
  if (parting) {
    handle.value = "0";
    apart();
    new IntersectionObserver(([entry], observer) => {
      if (!entry.isIntersecting && entry.boundingClientRect.bottom > 0) return;
      observer.disconnect();
      let began: number | undefined;
      const step = (stamp: number) => {
        if (!parting) return;
        began ??= stamp;
        const t = Math.min(1, (stamp - began - 350) / 1100);
        handle.value = String(Math.round(100 * (t <= 0 ? 0 : 1 - (1 - t) ** 3)));
        apart();
        if (t < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }, { threshold: 0.6 }).observe(chart);
  }
}

// The log demo: note which seconds had a key or a tap in the box. The box's text is never read.
const demo = document.querySelector<HTMLElement>("[data-demo]");
if (demo) {
  const box = demo.querySelector("textarea")!;
  const squares = [...demo.querySelectorAll<HTMLElement>(".log-seconds i")];
  const value = (name: string) => demo.querySelector<HTMLElement>(`[data-field="${name}"] b`)!;
  const touched = new Set<number>();
  let clock: number | undefined;

  const write = () => {
    const now = Math.floor(Date.now() / 1000);
    let mask = 0n;
    let busy = 0;
    squares.forEach((square, i) => {
      // Bit i is the second i places into the minute that ends now, as in the real log.
      const on = touched.has(now - 59 + i);
      square.toggleAttribute("data-on", on);
      if (on) { mask |= 1n << BigInt(i); busy++; }
    });
    for (const second of touched) if (second < now - 59) touched.delete(second);
    value("ts").textContent = String(now + 1);
    value("input").textContent = `"${mask.toString(16).padStart(15, "0")}"`;
    value("prev").textContent = value("hash").textContent = '"…"';
    demo.querySelector("[data-busy]")!.textContent = String(busy);
    if (!touched.size) { clearInterval(clock); clock = undefined; }
  };
  const mark = () => {
    const which = demo.querySelector<HTMLElement>("[data-which]")!;
    which.textContent = which.dataset.demoText!;
    touched.add(Math.floor(Date.now() / 1000));
    write();
    clock ??= window.setInterval(write, 1000);
  };
  for (const type of ["keydown", "input", "pointerdown"]) box.addEventListener(type, mark);

  const meaning = demo.querySelector<HTMLElement>(".log-meaning")!;
  for (const field of demo.querySelectorAll<HTMLElement>("[data-field]")) {
    const explain = () => { meaning.textContent = field.dataset.meaning!; };
    for (const type of ["pointerenter", "focus", "click"]) field.addEventListener(type, explain);
  }
}

// The closing name, in the hero's big pixels. The slabs behind the letters turn to face away from the pointer.
const name = document.querySelector<HTMLElement>("[data-name]");
const canvas = name?.querySelector("canvas");
const context = canvas?.getContext("2d", { willReadFrequently: true });
if (name && canvas && context) {
  // Canvas pixels are little-endian ABGR.
  const PAPER = 0xfff6faff;
  const ORANGE = 0xff2f70d9;
  const DEEP = 0xff12438f;
  const INK = 0xff111111;
  let bayer = [[0]];
  for (let size = 1; size < 8; size *= 2) {
    bayer = Array.from({ length: size * 2 }, (_, y) => Array.from({ length: size * 2 }, (_, x) =>
      4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1]));
  }
  const limit = (col: number, row: number) => (bayer[row & 7][col & 7] + 0.5) / 64;

  let image: ImageData | undefined;
  let letters = new Uint8Array(0);
  let cols = 0;
  let rows = 0;
  let depth = 7;
  let appear = still.matches ? 1 : 0;
  const rest = { x: 1, y: 1 };
  const goal = { ...rest };
  const view = { ...rest };
  let lamp: { col: number; row: number } | null = null;

  const paint = () => {
    if (!image) return;
    const pixels = new Uint32Array(image.data.buffer);
    const inside = (col: number, row: number) => col >= 0 && row >= 0 && col < cols && row < rows && letters[row * cols + col] === 1;
    for (let row = 0, i = 0; row < rows; row++) {
      for (let col = 0; col < cols; col++, i++) {
        let colour = 0;
        if (appear >= 1 || limit(col + 3, row + 5) < appear) {
          if (inside(col, row)) {
            // The face thins into orange towards its foot, except under the pointer's light.
            const glow = lamp ? Math.max(0, 1 - Math.hypot(col - lamp.col, row - lamp.row) / (rows * 0.8)) : 0;
            colour = Math.max(0, row / rows - 0.45) * 0.9 - glow > limit(col, row) ? ORANGE : PAPER;
          } else {
            for (let back = 1; back <= depth; back++) {
              if (!inside(col - Math.round(back * view.x), row - Math.round(back * view.y))) continue;
              colour = (back / depth) * 0.8 > limit(col, row) ? INK : DEEP;
              break;
            }
          }
        }
        pixels[i] = colour;
      }
    }
    context.putImageData(image, 0, 0);
  };

  const build = () => {
    const width = name.clientWidth;
    if (!width) return;
    const cell = width < 640 ? 3 : 6;
    cols = Math.ceil(width / cell);
    depth = width < 640 ? 4 : 7;
    const font = (size: number) => `800 ${size}px "Geist Variable", system-ui, sans-serif`;
    context.font = font(100);
    const size = (100 * (cols - 2 * depth - 2)) / context.measureText("Parallax").width;
    rows = Math.ceil(size * 0.76) + 2 * depth + 1;
    canvas.width = cols;
    canvas.height = rows;
    canvas.style.width = `${cols * cell}px`;
    canvas.style.height = `${rows * cell}px`;
    context.font = font(size);
    context.textAlign = "center";
    context.textBaseline = "alphabetic";
    context.fillText("Parallax", cols / 2, rows - depth - 1);
    const drawn = context.getImageData(0, 0, cols, rows).data;
    letters = Uint8Array.from({ length: cols * rows }, (_, i) => (drawn[i * 4 + 3] > 120 ? 1 : 0));
    image = context.createImageData(cols, rows);
    name.setAttribute("data-drawn", "");
    paint();
  };

  let frame: number | undefined;
  let began: number | undefined;
  const step = (stamp: number) => {
    frame = undefined;
    began ??= stamp;
    appear = Math.min(1, (stamp - began) / 1100);
    view.x += (goal.x - view.x) * 0.2;
    view.y += (goal.y - view.y) * 0.2;
    paint();
    if (appear < 1 || Math.abs(goal.x - view.x) + Math.abs(goal.y - view.y) > 0.02) queue();
  };
  const queue = () => { frame ??= requestAnimationFrame(step); };

  const turn = (event: PointerEvent) => {
    if (still.matches || !cols) return;
    const box = canvas.getBoundingClientRect();
    const x = (event.clientX - box.left) / box.width;
    const y = (event.clientY - box.top) / box.height;
    goal.x = clamp((0.5 - x) * 2.4, -1, 1);
    goal.y = clamp((0.5 - y) * 2, -1, 1);
    lamp = { col: x * cols, row: y * rows };
    queue();
  };
  const settle = () => { Object.assign(goal, rest); lamp = null; queue(); };
  canvas.addEventListener("pointermove", turn);
  canvas.addEventListener("pointerdown", turn);
  canvas.addEventListener("pointerleave", settle);
  canvas.addEventListener("blur", settle);
  canvas.addEventListener("keydown", (event) => {
    const by = { ArrowLeft: [1, 0], ArrowRight: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[event.key];
    if (!by || still.matches) return;
    event.preventDefault();
    goal.x = clamp(goal.x + by[0] * 0.5, -1, 1);
    goal.y = clamp(goal.y + by[1] * 0.5, -1, 1);
    queue();
  });

  document.fonts.load('800 100px "Geist Variable"').finally(() => {
    new ResizeObserver(build).observe(name);
    new IntersectionObserver(([entry], observer) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      if (still.matches) { appear = 1; paint(); } else queue();
    }, { threshold: 0.3 }).observe(name);
  });
}
