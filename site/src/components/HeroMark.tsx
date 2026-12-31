// Rendered at build time; landing/behaviour.ts moves the two squares apart with the pointer. The overlap is the back
// square cut to the front one, so it follows both.
export default function HeroMark() {
  return (
    <svg data-hero-mark className="block h-auto w-full overflow-visible" viewBox="6 6 52 52" aria-hidden="true">
      <defs>
        <clipPath id="hero-mark-front">
          <rect className="hero-mark-row" data-way="-1" x="20" y="20" width="38" height="38" rx="10" />
        </clipPath>
      </defs>
      <rect x="6" y="6" width="52" height="52" fill="transparent" />
      <g className="hero-mark-arrival hero-mark-arrival-top pointer-events-none">
        <rect className="hero-mark-row" data-way="1" x="6" y="6" width="38" height="38" rx="10" fill="var(--ink)" />
      </g>
      <g className="hero-mark-arrival hero-mark-arrival-bottom pointer-events-none">
        <rect className="hero-mark-row" data-way="-1" x="20" y="20" width="38" height="38" rx="10" fill="var(--accent)" />
      </g>
      <g className="pointer-events-none" clipPath="url(#hero-mark-front)">
        <rect className="hero-mark-row" data-way="1" x="6" y="6" width="38" height="38" rx="10"
          style={{ fill: "color-mix(in srgb, var(--accent) 55%, var(--ink))" }} />
      </g>
    </svg>
  );
}
