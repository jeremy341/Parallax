// The home page's day graph (app/ui/HourColumns.tsx) without React: point at, tap or focus an hour to read it, and
// the arrow keys move between hours.
const day = document.querySelector<HTMLElement>("[data-day]");
const chart = day?.querySelector<HTMLElement>(".hc");
const reading = day?.querySelector<HTMLElement>(".hc-reading");

if (chart && reading) {
  const columns = [...chart.querySelectorAll<HTMLButtonElement>(".hc-col")];
  const idle = reading.textContent ?? "";

  const pick = (column?: HTMLButtonElement) => {
    for (const other of columns) other.toggleAttribute("data-on", other === column);
    chart.toggleAttribute("data-picked", Boolean(column));
    reading.textContent = column?.dataset.read ?? idle;
  };

  columns.forEach((column, i) => {
    column.addEventListener("pointerenter", () => pick(column));
    // A tap's pick stays; a mouse's goes when it leaves.
    column.addEventListener("pointerleave", (event) => { if (event.pointerType !== "touch") pick(); });
    column.addEventListener("click", () => pick(column));
    column.addEventListener("focus", () => {
      for (const other of columns) other.tabIndex = other === column ? 0 : -1;
      pick(column);
    });
    column.addEventListener("blur", () => pick());
    column.addEventListener("keydown", (event) => {
      const next = event.key === "ArrowRight" ? i + 1 : event.key === "ArrowLeft" ? i - 1
        : event.key === "Home" ? 0 : event.key === "End" ? columns.length - 1 : null;
      if (next === null) return;
      event.preventDefault();
      columns[Math.max(0, Math.min(columns.length - 1, next))].focus();
    });
  });
}

export {};
