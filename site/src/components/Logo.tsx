// The Parallax mark: one bar seen from two positions. Its colours are the brand mark's: ink and orange.
export default function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="6 16 52 32" aria-hidden="true">
      <rect x="6" y="16" width="12" height="13" fill="var(--ink)" />
      <rect x="20" y="16" width="24" height="13" fill="var(--accent)" />
      <rect x="20" y="35" width="24" height="13" fill="var(--accent)" />
      <rect x="46" y="35" width="12" height="13" fill="var(--ink)" fillOpacity=".35" />
    </svg>
  );
}
