// One number with its name, in a quiet card. A small square beside the name says which side the number belongs to:
// counted time, or (striped) agent runtime, which is never added to it.
export function StatTile({ label, value, note, colour }: { label: string; value: string; note?: string; colour?: string }) {
  return (
    <div className="ui-tile">
      <p className="ui-tile-label">
        {colour && <span aria-hidden="true" className={`swatch${colour === "var(--agent)" ? " swatch-stripe" : ""}`} style={colour === "var(--agent)" ? undefined : { background: colour }} />}
        {label}
      </p>
      {/* A long name is cut with an ellipsis rather than broken mid-word; numbers are short enough never to be cut. */}
      <p className={`ui-tile-value${value === "Not reported" ? " !text-[14px] text-dim" : value.length > 12 ? " truncate !text-[18px]" : ""}`} title={value}>
        {value}
      </p>
      {note && <p className="ui-caption mt-1">{note}</p>}
    </div>
  );
}
