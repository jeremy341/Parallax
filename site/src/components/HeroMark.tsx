import { useHeroPointer } from "./useHeroPointer";

export default function HeroMark() {
  const { upper, lower, move, reset } = useHeroPointer<SVGGElement>(2.6);

  return (
    <svg data-hero-mark className="block h-auto w-full overflow-visible" viewBox="6 16 52 32" aria-hidden="true" onPointerMove={move} onPointerLeave={reset}>
      <rect x="6" y="16" width="52" height="32" fill="transparent" />
      <g className="hero-mark-arrival hero-mark-arrival-top pointer-events-none">
        <g ref={upper} className="hero-mark-row">
          <rect x="6" y="16" width="12" height="13" fill="var(--ink)" />
          <rect x="20" y="16" width="24" height="13" fill="var(--accent)" />
        </g>
      </g>
      <g className="hero-mark-arrival hero-mark-arrival-bottom pointer-events-none">
        <g ref={lower} className="hero-mark-row">
          <rect x="20" y="35" width="24" height="13" fill="var(--accent)" />
          <rect x="46" y="35" width="12" height="13" fill="var(--ink)" fillOpacity=".35" />
        </g>
      </g>
    </svg>
  );
}
