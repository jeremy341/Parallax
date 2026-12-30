// The Parallax mark: two overlapping squares, the same work seen from two places. Its colours are the brand mark's: ink
// and orange, and between the two where they overlap. A page that recolours it can set --overlap.
export default function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="6 6 52 52" aria-hidden="true">
      <rect x="6" y="6" width="38" height="38" rx="10" fill="var(--ink)" />
      <rect x="20" y="20" width="38" height="38" rx="10" fill="var(--accent)" />
      <path d="M30 20h14v14a10 10 0 0 1-10 10H20V30a10 10 0 0 1 10-10z" style={{ fill: "var(--overlap, color-mix(in srgb, var(--accent) 55%, var(--ink)))" }} />
    </svg>
  );
}
