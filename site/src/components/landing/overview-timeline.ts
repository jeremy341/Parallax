// The overview's mark-to-timeline morph and its scrubber, over the markup OverviewTimeline.tsx renders.
import { activeAt, clock, duration, initialMinute, intervals, position, readingAt, tracks } from "./timeline-data";

// How far into the morph each block starts and ends.
const phases = [
  { name: "human", start: 0.02, end: 0.88 },
  { name: "agent", start: 0.09, end: 0.94 },
  { name: "guide", start: 0.18, end: 1 },
  { name: "rail", start: 0, end: 0.76 },
];

const clamp = (value: number) => Math.max(0, Math.min(1, value));

function smoothstep(value: number) {
  const t = clamp(value);
  return t * t * (3 - 2 * t);
}

function setUp(host: HTMLElement) {
  const panel = host.querySelector<HTMLElement>(".morph-chart")!;
  const button = host.querySelector<HTMLButtonElement>(".morph-explore")!;
  const back = panel.querySelector<HTMLButtonElement>(".morph-heading button")!;
  const slider = panel.querySelector<HTMLInputElement>('input[type="range"]')!;
  const guideLine = panel.querySelector<HTMLElement>(".morph-guide")!;
  const handle = panel.querySelector<HTMLElement>(".morph-handle")!;
  const time = panel.querySelector("time")!;
  const list = panel.querySelector(".morph-reading ul")!;
  const segments = [...panel.querySelectorAll<HTMLElement>("[data-span]")];
  const blocks = [...host.querySelectorAll<HTMLElement>("[data-block]")];

  const pieces = phases.flatMap(phase => {
    const block = host.querySelector<HTMLElement>(`[data-block="${phase.name}"]`);
    const target = panel.querySelector<HTMLElement>(`[data-target="${phase.name}"]`);
    return block && target ? [{ ...phase, block, target }] : [];
  });
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  let progress = 0;
  let open = false;
  let frame = 0;
  let override: { to: 0 | 1; scroll: number } | undefined;
  let animation: { from: number; to: 0 | 1; start: number } | undefined;
  let minute = initialMinute;
  let preview: number | null = null;
  let previewMark: HTMLElement | undefined;
  let dragPointer: number | null = null;

  function place(piece: typeof pieces[number]) {
    const { block, target, name, start, end } = piece;
    const phase = smoothstep((progress - start) / (end - start));
    // The children share the same stage. The offset parent's bounds give
    // the original mark position independently of the current transform.
    const origin = block.parentElement?.getBoundingClientRect();
    if (!origin) return;
    const mark = getComputedStyle(block);
    const bounds = target.getBoundingClientRect();
    const x = bounds.left - origin.left - parseFloat(mark.left);
    const y = bounds.top - origin.top - parseFloat(mark.top);
    const scaleX = 1 + (bounds.width / parseFloat(mark.width) - 1) * phase;
    const scaleY = 1 + (bounds.height / parseFloat(mark.height) - 1) * phase;
    block.style.transform = phase ? `translate(${x * phase}px, ${y * phase}px) scale(${scaleX}, ${scaleY})` : "";
    if (name === "agent" || name === "human") {
      const radius = 5 * phase;
      block.style.borderRadius = `${radius / scaleX}px / ${radius / scaleY}px`;
    }
  }

  function drawPreview() {
    if (preview === null || preview === minute) {
      previewMark?.remove();
      previewMark = undefined;
      return;
    }
    if (!previewMark) {
      previewMark = document.createElement("span");
      previewMark.className = "morph-preview";
      previewMark.setAttribute("aria-hidden", "true");
      previewMark.append(document.createElement("span"));
      handle.after(previewMark);
    }
    previewMark.style.left = position(preview);
    previewMark.firstElementChild!.textContent = clock(preview);
  }

  function setPreview(next: number | null) {
    preview = next;
    drawPreview();
  }

  function setMinute(next: number) {
    slider.value = String(next);
    if (next === minute) return;
    minute = next;
    const active = activeAt(minute);
    for (const segment of segments) segment.toggleAttribute("data-active", active.includes(intervals[Number(segment.dataset.span)]));
    for (const block of blocks) block.toggleAttribute("data-active", active.some(span => span.anchor && span.kind === block.dataset.block));
    slider.setAttribute("aria-valuetext", `${clock(minute)}. ${readingAt(minute)}.`);
    guideLine.style.left = handle.style.left = position(minute);
    time.dateTime = time.textContent = clock(minute);
    list.replaceChildren(...(active.length ? active.map(({ kind, label }) => {
      const item = document.createElement("li");
      item.dataset.kind = kind;
      const dot = document.createElement("i");
      dot.setAttribute("aria-hidden", "true");
      const track = document.createElement("strong");
      track.textContent = tracks[kind];
      item.append(dot, track, ` · ${label}`);
      return item;
    }) : [Object.assign(document.createElement("li"), { textContent: "No activity at this time" })]));
    drawPreview();
    const guide = pieces.find(piece => piece.name === "guide");
    if (guide && progress > 0) place(guide);
  }

  const render = (next: number) => {
    const reveal = smoothstep((next - 0.38) / 0.48);
    const opacity = smoothstep((next - 0.42) / 0.45);
    const detail = smoothstep((next - 0.56) / 0.34);
    const ready = next === 1;
    if (progress > 0 && next === 0) setMinute(initialMinute);
    progress = next;
    host.style.setProperty("--mark-ui", String(1 - smoothstep(next / 0.3)));
    host.style.setProperty("--chart-ui", String(opacity));
    host.style.setProperty("--chart-detail", String(detail));
    host.style.setProperty("--chart-reveal", `${opacity * 100}%`);
    host.style.setProperty("--chart-clip", reveal === 1 ? "none" : `inset(${(1 - reveal) * 50}% 0)`);
    host.toggleAttribute("data-revealing", opacity > 0);
    host.toggleAttribute("data-ready", ready);
    pieces.forEach(place);

    if (ready === open) return;
    open = ready;
    button.setAttribute("aria-expanded", String(ready));
    if (ready) {
      panel.inert = false;
      if (document.activeElement === button) slider.focus({ preventScroll: true });
      button.inert = true;
    } else {
      dragPointer = null;
      setPreview(null);
      button.inert = false;
      if (panel.contains(document.activeElement)) button.focus({ preventScroll: true });
      panel.inert = true;
    }
  };

  const update = (now: number) => {
    frame = 0;
    const viewport = document.documentElement.clientHeight;
    const bounds = host.getBoundingClientRect();
    const start = Math.max(viewport * 0.55, viewport - bounds.height - 20);
    const distance = Math.min(220, start * 0.65);
    const scrolled = clamp((start - bounds.top) / distance);
    const reduce = reducedMotion.matches;

    if (animation) {
      const elapsed = reduce ? 1 : clamp((now - animation.start) / 420);
      const { from, to } = animation;
      render(from + (to - from) * smoothstep(elapsed));
      if (elapsed < 1) {
        queue();
        return;
      }
      animation = undefined;
    }

    if (bounds.bottom <= 0 || bounds.top >= viewport) override = undefined;
    // Continue from the chosen state as scrolling resumes, without moving the page.
    const next = override ? clamp(override.to + (window.scrollY - override.scroll) / distance) : scrolled;
    if (next === scrolled && (next === 0 || next === 1)) override = undefined;
    render(reduce ? Number(next >= 0.6) : next >= 0.995 ? 1 : next);
  };

  const queue = () => {
    if (!frame) frame = requestAnimationFrame(update);
  };

  const move = (to: 0 | 1) => {
    override = { to, scroll: window.scrollY };
    animation = { from: progress, to, start: performance.now() };
    queue();
  };

  button.addEventListener("click", () => move(1));
  back.addEventListener("click", () => move(0));
  panel.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    move(0);
  });

  const pointerMinute = (event: PointerEvent) => {
    const bounds = slider.getBoundingClientRect();
    return Math.round(clamp((event.clientX - bounds.left) / bounds.width) * duration);
  };
  slider.addEventListener("input", () => setMinute(slider.valueAsNumber));
  slider.addEventListener("pointerdown", (event) => {
    if (!event.isPrimary || event.button !== 0) return;
    event.preventDefault();
    dragPointer = event.pointerId;
    slider.focus({ preventScroll: true });
    slider.setPointerCapture(event.pointerId);
    setPreview(null);
    setMinute(pointerMinute(event));
  });
  slider.addEventListener("pointermove", (event) => {
    if (event.pointerId === dragPointer) setMinute(pointerMinute(event));
    else if (event.pointerType === "mouse" && dragPointer === null) setPreview(pointerMinute(event));
  });
  slider.addEventListener("pointerup", (event) => {
    if (event.pointerId === dragPointer) setMinute(pointerMinute(event));
  });
  slider.addEventListener("lostpointercapture", () => { dragPointer = null; });
  slider.addEventListener("pointerleave", () => setPreview(null));

  const resize = new ResizeObserver(queue);
  resize.observe(host);
  resize.observe(panel);
  new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting) window.addEventListener("scroll", queue, { passive: true });
    else window.removeEventListener("scroll", queue);
    queue();
  }).observe(host);
  reducedMotion.addEventListener("change", queue);
  queue();
}

const host = document.querySelector<HTMLElement>(".overview-timeline");
if (host) setUp(host);
