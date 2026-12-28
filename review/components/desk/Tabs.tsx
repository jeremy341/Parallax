"use client";

// Tabs that keep every panel mounted, so nothing typed is lost by looking elsewhere. Arrow keys move along the row.
import { useState, type KeyboardEvent, type ReactNode } from "react";

interface TabItem { id: string; label: string; count?: number; content: ReactNode }

export function Tabs({ label, tabs, className = "" }: { label: string; tabs: TabItem[]; className?: string }) {
  const [picked, setPicked] = useState(tabs[0]?.id);
  const current = tabs.some((tab) => tab.id === picked) ? picked : tabs[0]?.id;
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const at = tabs.findIndex((tab) => tab.id === current);
    const next = tabs[(at + step + tabs.length) % tabs.length];
    setPicked(next.id);
    (event.currentTarget.querySelector(`[data-tab="${next.id}"]`) as HTMLElement | null)?.focus();
  };
  return (
    <div className={`dk-tabs ${className}`}>
      <div role="tablist" aria-label={label} className="dk-tablist" onKeyDown={key}>
        {tabs.map((tab) => (
          <button key={tab.id} type="button" role="tab" data-tab={tab.id} id={`tab-${tab.id}`} aria-controls={`panel-${tab.id}`}
            aria-selected={tab.id === current} tabIndex={tab.id === current ? 0 : -1} onClick={() => setPicked(tab.id)}>
            {tab.label}
            {tab.count ? <span className="hc-count">{tab.count}</span> : null}
          </button>
        ))}
      </div>
      {tabs.map((tab) => (
        <div key={tab.id} role="tabpanel" id={`panel-${tab.id}`} aria-labelledby={`tab-${tab.id}`} hidden={tab.id !== current} tabIndex={0} className="dk-tabpanel">
          {tab.content}
        </div>
      ))}
    </div>
  );
}
