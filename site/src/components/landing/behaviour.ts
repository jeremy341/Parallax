// The landing page's small movements: the floating nav, the hero mark, the two-views chart and the footer name.

// The floating nav shows once the hero has scrolled away and marks the section being read.
const nav = document.querySelector<HTMLElement>('nav[aria-label="Sections"]');
if (nav) {
  const links = [...nav.querySelectorAll<HTMLAnchorElement>("[data-section]")];
  let frame: number | undefined;
  const update = () => {
    frame = undefined;
    const shown = window.scrollY > window.innerHeight * 0.6;
    for (const name of ["visible", "translate-y-0", "opacity-100"]) nav.classList.toggle(name, shown);
    for (const name of ["invisible", "-translate-y-2", "opacity-0"]) nav.classList.toggle(name, !shown);
    const line = window.innerHeight * 0.4;
    let current: string | undefined;
    for (const { dataset } of links) {
      const section = document.getElementById(dataset.section!);
      if (section && section.getBoundingClientRect().top <= line) current = dataset.section;
    }
    for (const link of links) {
      if (link.dataset.section === current) link.setAttribute("aria-current", "location");
      else link.removeAttribute("aria-current");
    }
  };
  const queueUpdate = () => { frame ??= requestAnimationFrame(update); };
  window.addEventListener("scroll", queueUpdate, { passive: true });
  window.addEventListener("resize", queueUpdate);
  update();
}

// The two rows of the hero mark part with the pointer.
const mark = document.querySelector<SVGSVGElement>("[data-hero-mark]");
if (mark) {
  const [upper, lower] = mark.querySelectorAll<SVGGElement>(".hero-mark-row");
  const shift = (offset: number) => {
    upper.style.setProperty("--hero-pointer-shift", `${offset}px`);
    lower.style.setProperty("--hero-pointer-shift", `${-offset}px`);
  };
  mark.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch" || !matchMedia("(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)").matches) return;
    const box = mark.getBoundingClientRect();
    const position = ((event.clientX - box.left) / box.width) * 2 - 1;
    shift(Math.max(-1, Math.min(1, position)) * 2.6);
  });
  mark.addEventListener("pointerleave", () => shift(0));
}

// The two-views chart reads out one column, by pointer or arrow keys.
const chart = document.querySelector<HTMLElement>('#views [role="application"]');
const readout = chart?.closest("figure")?.querySelector<HTMLElement>("[aria-live]");
if (chart && readout) {
  const columns = [...chart.children] as HTMLElement[];
  const rest = readout.textContent;
  let selected: number | null = null;
  const select = (next: number | null) => {
    if (next === selected) return;
    if (selected !== null) columns[selected].classList.remove("bg-card-2");
    selected = next;
    if (next !== null) columns[next].classList.add("bg-card-2");
    readout.textContent = next === null ? rest : columns[next].dataset.readout!;
  };
  columns.forEach((column, i) => {
    column.addEventListener("pointerenter", () => select(i));
    column.addEventListener("pointerdown", () => select(i));
  });
  chart.addEventListener("pointerleave", () => select(null));
  chart.addEventListener("keydown", (event) => {
    const last = columns.length - 1;
    const next =
      event.key === "ArrowRight" ? (selected === null ? 0 : Math.min(last, selected + 1))
      : event.key === "ArrowLeft" ? (selected === null ? last : Math.max(0, selected - 1))
      : event.key === "Home" ? 0
      : event.key === "End" ? last
      : null;
    if (event.key === "Escape") select(null);
    if (next === null) return;
    event.preventDefault();
    select(next);
  });
}

// The footer name shows the timeline inside its letters along the pointer's trail.
const name = document.querySelector<SVGSVGElement>(".footer-wordmark");
if (name) {
  const trail = name.querySelector("polyline")!;
  const tip = name.querySelector("circle")!;
  let points: DOMPoint[] = [];
  name.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch" || !matchMedia("(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)").matches) return;
    const screen = name.getScreenCTM();
    if (!screen) return;
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(screen.inverse());
    const previous = points.at(-1);
    if (previous) {
      const distance = Math.hypot(point.x - previous.x, point.y - previous.y);
      if (distance < 7) return;
      if (distance > 65) points = [];
    }
    points.push(point);
    if (points.length > 6) points.shift();
    trail.setAttribute("points", points.map(({ x, y }) => `${x},${y}`).join(" "));
    tip.setAttribute("cx", String(point.x));
    tip.setAttribute("cy", String(point.y));
    name.setAttribute("data-revealing", "");
  });
  const leave = () => {
    points = [];
    name.removeAttribute("data-revealing");
  };
  name.addEventListener("pointerleave", leave);
  name.addEventListener("pointercancel", leave);
}
