// One number with its name. The rule above it says which side the number belongs to.
export function StatTile({ label, value, note, colour, main = false, feature = false }: { label: string; value: string; note?: string; colour?: string; main?: boolean; feature?: boolean }) {
  return (
    <div className={`ui-tile${main ? " col-span-2 lg:col-span-1" : ""}${feature ? " ui-tile-feature" : ""}`}>
      <span aria-hidden="true" className="ui-tile-rule" style={colour ? { background: colour === "var(--agent)" ? "var(--hatch-fill)" : colour } : undefined} />
      <p className="ui-caption">{label}</p>
      {/* A long name is cut with an ellipsis rather than broken mid-word; numbers are short enough never to be cut. */}
      <p
        className={`ui-tile-value${value === "Not reported" ? " !text-[15px] text-dim" : value.length > 12 ? " truncate !text-[20px]" : main ? " !text-[40px] !leading-[44px]" : ""}`}
        title={value}
      >
        {value}
      </p>
      {note && <p className={`ui-caption mt-1${feature ? "" : " !text-subtle"}`}>{note}</p>}
    </div>
  );
}
