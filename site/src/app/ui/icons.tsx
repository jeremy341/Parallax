// Small line icons drawn for the dashboard: 16px, 1.5 stroke, in the text colour.
const PATHS = {
  today: "M8 5a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM8 1.5V3M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1 1M11.6 11.6l1 1M12.6 3.4l-1 1M4.4 11.6l-1 1",
  trends: "M2 2v12h12M4.5 10.5l2.5-3 2.5 2 4-5",
  projects: "M2 12V4.5A1.5 1.5 0 0 1 3.5 3H6l1.5 2h5A1.5 1.5 0 0 1 14 6.5V12a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12Z",
  tools: "M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5",
  prompts: "M3 3h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H7l-3 2.5V11H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z",
  habits: "M3.5 3h9A1.5 1.5 0 0 1 14 4.5v8a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12.500v-8A1.500 1.500 0 0 1 3.500 3ZM2 6.500h12M5.500 1.500v3M10.500 1.500v3",
  computers: "M3 3h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM8 11v2.5M5 13.5h6",
  leaderboard: "M2 13h12M3 13V8h3v5M6 13V3h4v10M10 13V6h3v7",
  settings: "M2 4h3m3 0h6M2 8h7m3 0h2M2 12h3m3 0h6M5 2.5v3M9 6.5v3M5 10.5v3",
  review: "M5 3H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V4a1 1 0 0 0-1-1h-1M6 2h4a1 1 0 0 1 1 1v1a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1ZM5.5 9.5 7 11l3.5-3.5",
  admin: "M8 2 3 4v3.5c0 3.2 2 5.2 5 6.5 3-1.3 5-3.3 5-6.5V4L8 2ZM6 8l1.4 1.4L10 6.8",
  docs: "M4 2h5l3 3v8.500a.5.5 0 0 1-.5.5h-7.500a.5.5 0 0 1-.5-.5v-11A.5.5 0 0 1 4 2ZM9 2v3h3M5.500 8.500h5M5.500 11h5",
  external: "M9 2.5h4.5V7M13.5 2.5l-6 6M7 4H3.5a1 1 0 0 0-1 1v7.5a1 1 0 0 0 1 1H11a1 1 0 0 0 1-1V9",
  left: "M10 3.5 5.5 8l4.5 4.5",
  right: "M6 3.5 10.5 8 6 12.5",
  down: "M3.5 6 8 10.5 12.5 6",
  up: "M3.5 10 8 5.5l4.5 4.5",
  check: "M3 8.5 6.5 12 13 4.5",
  keys: "M2.5 4h11a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM4.5 6.5h.01M8 6.5h.01M11.5 6.5h.01M5 9.5h6",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, className = "" }: { name: IconName; className?: string }) {
  return (
    <svg aria-hidden="true" className={`size-4 flex-none ${className}`} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <path d={PATHS[name]} />
    </svg>
  );
}
