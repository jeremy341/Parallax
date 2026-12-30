// brand/parallax-mark.svg, with the two inks following the theme.
export function Mark() {
  return (
    <svg viewBox="0 0 64 64" aria-hidden="true">
      <rect x="6" y="6" width="38" height="38" rx="10" fill="var(--text)" />
      <rect x="20" y="20" width="38" height="38" rx="10" fill="var(--accent)" />
      <path d="M30 20h14v14a10 10 0 0 1-10 10H20V30a10 10 0 0 1 10-10z" style={{ fill: "color-mix(in srgb, var(--accent) 55%, var(--text))" }} />
    </svg>
  );
}
