export function SegmentedControl<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: readonly (readonly [T, string])[]; onChange: (value: T) => void }) {
  return (
    <div className="ui-segmented" role="group" aria-label={label}>
      {options.map(([id, text]) => (
        <button key={id} type="button" className="ui-segment" aria-pressed={value === id} onClick={() => onChange(id)}>
          {text}
        </button>
      ))}
    </div>
  );
}
