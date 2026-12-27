"use client";

// Keeps the claim while the page is in use: renewed every five minutes while it shows and was touched lately.
// Left alone, the claim runs out by itself after 30 minutes.
import { useEffect } from "react";
import { renew } from "@/lib/actions/review";
import { useDesk } from "./DeskState";

const EVERY = 5 * 60_000;

export function Heartbeat() {
  const { w, desk } = useDesk();
  const mine = w.claim?.mine === true;
  useEffect(() => {
    if (!mine) return;
    let touched = Date.now();
    const touch = () => (touched = Date.now());
    const events = ["pointerdown", "keydown", "focus", "scroll"];
    events.forEach((name) => window.addEventListener(name, touch, true));
    const timer = setInterval(() => {
      if (document.visibilityState === "visible" && Date.now() - touched < 2 * EVERY) void renew(w.program.slug, w.id, desk.csrf);
    }, EVERY);
    return () => {
      clearInterval(timer);
      events.forEach((name) => window.removeEventListener(name, touch, true));
    };
  }, [mine, w.program.slug, w.id, desk.csrf]);
  return null;
}
