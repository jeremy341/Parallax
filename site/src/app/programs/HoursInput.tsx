/** A length of time as hours and minutes. */
export function HoursInput({ label, secs, onChange }: { label: string; secs: number; onChange: (secs: number) => void }) {
  const total = Math.floor(secs / 60);
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  const whole = (value: string, most: number) => Math.min(most, Math.max(0, Math.floor(Number(value) || 0)));
  return (
    <fieldset className="rf-hours">
      <legend className="rf-label">{label}</legend>
      <label><input className="rf-input" name="hours" type="number" min={0} max={9999} inputMode="numeric" value={hours} onChange={(e) => onChange(whole(e.target.value, 9999) * 3600 + minutes * 60)} /> hours</label>
      <label><input className="rf-input" name="minutes" type="number" min={0} max={59} inputMode="numeric" value={minutes} onChange={(e) => onChange(hours * 3600 + whole(e.target.value, 59) * 60)} /> minutes</label>
    </fieldset>
  );
}
