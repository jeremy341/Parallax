// The Parallax mark: one bar seen from two positions. Colours are literal so the mark survives any restyle.
export default function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="6 16 52 32" aria-hidden="true">
      <rect x="6" y="16" width="12" height="13" fill="#f4f4f5" />
      <rect x="20" y="16" width="24" height="13" fill="#3ecbf5" />
      <rect x="20" y="35" width="24" height="13" fill="#ff4f9f" />
      <rect x="46" y="35" width="12" height="13" fill="#f4f4f5" fillOpacity=".4" />
    </svg>
  );
}
