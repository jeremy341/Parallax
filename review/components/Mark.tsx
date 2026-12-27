// brand/parallax-mark.svg, with the two inks following the theme.
export function Mark() {
  return (
    <svg viewBox="0 0 64 64" aria-hidden="true">
      <rect x="6" y="16" width="12" height="13" fill="var(--text)" />
      <rect x="20" y="16" width="24" height="13" fill="var(--accent)" />
      <rect x="20" y="35" width="24" height="13" fill="var(--accent)" />
      <rect x="46" y="35" width="12" height="13" fill="var(--text)" fillOpacity="0.35" />
    </svg>
  );
}
