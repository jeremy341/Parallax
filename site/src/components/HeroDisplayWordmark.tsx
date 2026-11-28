import { useHeroPointer } from "./useHeroPointer";

export default function HeroDisplayWordmark() {
  const { upper, lower, move, reset } = useHeroPointer<HTMLSpanElement>(16);

  return (
    <div className="hero-type-art" onPointerMove={move} onPointerLeave={reset}>
      <span className="hero-type-word">
        <span ref={upper} className="hero-type-upper">Parallax</span>
        <span ref={lower} className="hero-type-lower" aria-hidden="true">Parallax</span>
      </span>
    </div>
  );
}
