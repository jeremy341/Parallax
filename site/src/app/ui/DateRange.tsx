// The date range: arrows around a capsule that opens the presets and a custom start and end.
// The arrows move by the range's own length. The result is kept as a custom range, because the address has
// no other way to say it.
import * as Popover from "@radix-ui/react-popover";
import { useState } from "react";
import { datesIn, fromIso, iso, RANGES, type RangeId } from "../analytics";
import { shortDate } from "../format";
import { Button } from "./Button";
import { Icon } from "./icons";

export interface RangeValue {
  range: RangeId;
  from: string; // only used when range is "custom"; "" means the default
  to: string;
}

const shift = (date: string, days: number) => {
  const d = fromIso(date);
  return iso(new Date(d.getFullYear(), d.getMonth(), d.getDate() + days));
};

function spanText(first: string, last: string): string {
  const withYear = (d: string) => `${shortDate(d)}, ${d.slice(0, 4)}`;
  if (first === last) return shortDate(first);
  return first.slice(0, 4) === last.slice(0, 4) ? `${shortDate(first)} to ${shortDate(last)}` : `${withYear(first)} to ${withYear(last)}`;
}

export function DateRange({ value, today, onChange }: { value: RangeValue; today: string; onChange: (next: RangeValue) => void }) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState({ from: "", to: "" });

  // The dates actually shown: already limited to the last 12 months and never past today.
  const dates = datesIn(value.range, today, value.from || undefined, value.to || undefined);
  const n = dates.length;
  const first = dates[0] ?? "";
  const last = dates[n - 1] ?? "";
  const oldest = shift(today, -364); // history goes back no further

  const canBack = n > 0 && shift(first, -n) >= oldest;
  const canForward = n > 0 && last < today;
  const back = () => onChange({ range: "custom", from: shift(first, -n), to: shift(first, -1) });
  const forward = () => {
    // Stop at today and keep the length.
    const to = shift(last, n) > today ? today : shift(last, n);
    onChange({ range: "custom", from: shift(to, 1 - n), to });
  };

  const name = RANGES.find(([id]) => id === value.range)![1];
  const label = value.range !== "custom" ? name : n ? spanText(first, last) : "Custom";
  const valid = draft.from !== "" && draft.to !== "" && draft.from <= draft.to && draft.from >= oldest && draft.to <= today;

  const openChange = (next: boolean) => {
    if (next) setDraft({ from: first, to: last });
    setOpen(next);
  };

  const arrow = "!w-(--h) !flex-none !rounded-full !px-0";

  return (
    <div className="flex min-w-0 items-center gap-1">
      <Button variant="ghost" className={arrow} aria-label="Earlier dates" disabled={!canBack} onClick={back}>
        <Icon name="left" />
      </Button>
      <Popover.Root open={open} onOpenChange={openChange}>
        <Popover.Trigger className="ui-control ui-capsule min-w-0 flex-1 justify-center sm:min-w-[170px]">
          <span className="sr-only">Date range: </span>
          <span className="min-w-0 truncate">{label}</span>
          <Icon name="down" className="text-dim" />
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content className="app-ui ui-pop ui-pop-panel ui-scroll" sideOffset={6} collisionPadding={12} aria-label="Date range">
            <div className="grid grid-cols-2 gap-0.5">
              {RANGES.filter(([id]) => id !== "custom").map(([id, text]) => (
                <button
                  key={id}
                  type="button"
                  className="ui-option"
                  aria-pressed={value.range === id}
                  onClick={() => {
                    onChange({ range: id, from: "", to: "" });
                    setOpen(false);
                  }}
                >
                  {text}
                  {value.range === id && <Icon name="check" />}
                </button>
              ))}
            </div>
            <form
              className="mt-1.5 grid gap-2 border-t border-line px-1 pt-2.5 pb-1"
              onSubmit={(e) => {
                e.preventDefault();
                if (!valid) return;
                onChange({ range: "custom", ...draft });
                setOpen(false);
              }}
            >
              <p className="ui-label">Custom</p>
              <div className="grid grid-cols-2 gap-2">
                {(["from", "to"] as const).map((key) => (
                  <label key={key} className="ui-caption grid min-w-0 gap-1">
                    {key === "from" ? "From" : "To"}
                    <input
                      type="date"
                      className="ui-control w-full !px-2"
                      value={draft[key]}
                      min={oldest}
                      max={today}
                      onChange={(e) => setDraft({ ...draft, [key]: e.target.value })}
                    />
                  </label>
                ))}
              </div>
              <p className="ui-caption !text-subtle">Within the last 12 months.</p>
              <Button type="submit" variant="primary" disabled={!valid}>Apply</Button>
            </form>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
      <Button variant="ghost" className={arrow} aria-label="Later dates" disabled={!canForward} onClick={forward}>
        <Icon name="right" />
      </Button>
    </div>
  );
}
