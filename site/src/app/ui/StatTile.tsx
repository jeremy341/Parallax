// One number with its name. The small square says which side a number belongs to.
export function StatTile({ label, value, note, colour }: { label: string; value: string; note?: string; colour?: string }) {
  return (
    <div className="ui-tile">
      <p className="ui-caption flex items-center gap-2">
        {colour && <i aria-hidden="true" className="size-2.5 flex-none rounded-[3px]" style={{ background: colour }} />}
        {label}
      </p>
      {/* A long name is cut with an ellipsis rather than broken mid-word; numbers are short enough never to be cut. */}
      <p
        className={`ui-tile-value${value === "Not reported" ? " !text-[15px] text-dim" : value.length > 12 ? " truncate !text-[18px]" : ""}`}
        title={value}
      >
        {value}
      </p>
      {note && <p className="ui-caption mt-1 !text-subtle">{note}</p>}
    </div>
  );
}
