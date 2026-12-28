"use client";

// Reads the queue again every 20 seconds while the tab shows, if you leave it on.
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { pollWhileVisible } from "@/lib/pollWhileVisible";
import { readStored, writeStored } from "@/lib/stored";

const STORE = "parallax-review-live";

export function LiveRefresh() {
  const router = useRouter();
  const [live, setLive] = useState(false);
  useEffect(() => setLive(readStored(STORE) !== "off"), []);
  useEffect(() => (live ? pollWhileVisible(() => router.refresh(), 20_000, document) : undefined), [live, router]);
  return (
    <button type="button" className="hc-btn hc-btn-ghost hc-btn-sm rv-live" aria-pressed={live} title="Update the list by itself"
      onClick={() => { writeStored(STORE, live ? "off" : "on"); setLive(!live); }}>
      <i aria-hidden />
      {live ? "Live" : "Paused"}
    </button>
  );
}
