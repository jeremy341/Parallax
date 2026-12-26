// What `parallax login` lands on (/app/?connected=1): the mark assembles, snaps into the logo, and then travels to the
// sidebar's logo as the dashboard opens around it. It is decoration only. The dashboard says "This computer is
// connected" in its own status line, any key or press ends it at once, and it plays once per tab and never under
// reduced motion.
import { useEffect, useRef, useState } from "react";
import { mountStage } from "./stage";
import "./signup.css";

const SHOWN = "parallax.connected-shown";

function firstTime() {
  if (typeof window === "undefined" || new URLSearchParams(window.location.search).get("connected") !== "1") return false;
  if (matchMedia("(prefers-reduced-motion: reduce)").matches || matchMedia("(forced-colors: active)").matches) return false;
  try {
    return !sessionStorage.getItem(SHOWN);
  } catch {
    return false;
  }
}

export function ConnectedMoment() {
  const [open, setOpen] = useState(firstTime);
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const slot = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    try {
      sessionStorage.setItem(SHOWN, "1");
    } catch {
      /* it simply plays again after a reload */
    }
    const overlay = host.current!;
    const stage = mountStage(overlay, { canvas: canvas.current!, slot: slot.current, field: "orange", leanX: 0.4, leanY: 1.5 });
    overlay.dataset.drawn = "";
    const skip = () => setOpen(false);
    window.addEventListener("keydown", skip);
    window.addEventListener("pointerdown", skip);
    const timers = [
      window.setTimeout(() => stage.celebrate(), 1250),
      window.setTimeout(() => {
        // Whichever brand is on screen: the sidebar's, or the top bar's on a narrow window.
        const brand = [...document.querySelectorAll(".app-sidebar .app-brand svg, .app-header-brand svg")].find((logo) => logo.getBoundingClientRect().width > 0);
        overlay.dataset.leaving = "";
        stage.set({ field: "clear", slot: brand ?? slot.current, units: brand ? 52 : 60, leanX: 0, leanY: 0 });
      }, 2350),
      window.setTimeout(skip, 3050),
    ];
    return () => {
      timers.forEach(window.clearTimeout);
      window.removeEventListener("keydown", skip);
      window.removeEventListener("pointerdown", skip);
      stage.destroy();
    };
  }, [open]);

  if (!open) return null;
  return (
    <div className="connected-moment" aria-hidden="true" ref={host}>
      <canvas className="signed-out-field" ref={canvas} />
      <div className="connected-mark" ref={slot} />
      <p className="connected-words">Connected.</p>
    </div>
  );
}
