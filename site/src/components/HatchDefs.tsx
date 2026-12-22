// The hatched fill for agent runtime inside SVG charts: fill="url(#px-hatch)". HTML uses var(--hatch-fill).
export default function HatchDefs() {
  return (
    <svg width="0" height="0" aria-hidden="true" focusable="false" style={{ position: "absolute" }}>
      <defs>
        <pattern id="px-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="5" height="5" style={{ fill: "var(--faint)" }} />
          <rect width="1.5" height="5" style={{ fill: "var(--agent)" }} />
        </pattern>
      </defs>
    </svg>
  );
}
