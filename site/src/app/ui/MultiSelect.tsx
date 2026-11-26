// A filter that takes several choices, on Radix Popover. The rows are real checkboxes, so Tab and Space work
// natively. Down and Up move between the search box and the rows; Escape closes and returns focus to the button.
import * as Popover from "@radix-ui/react-popover";
import { useRef, useState, type KeyboardEvent } from "react";
import { Button } from "./Button";
import { Icon } from "./icons";

export interface Choice {
  value: string; // "" is allowed: it is a value of its own
  label: string;
}

/** "All", the one name, or "2 selected". */
export const summary = (choices: Choice[], selected: string[]): string => {
  if (selected.length === 0) return "All";
  if (selected.length === 1) return choices.find((c) => c.value === selected[0])?.label ?? selected[0];
  return `${selected.length} selected`;
};

/** Choices whose label contains the typed text, ignoring case and spaces at either end. */
export const matching = (choices: Choice[], query: string): Choice[] => {
  const q = query.trim().toLowerCase();
  return q ? choices.filter((c) => c.label.toLowerCase().includes(q)) : choices;
};

export function MultiSelect({ label, choices, selected, onChange, className = "" }: { label: string; choices: Choice[]; selected: string[]; onChange: (next: string[]) => void; className?: string }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);

  const shown = matching(choices, query);
  const text = summary(choices, selected);
  const lower = label.toLowerCase();

  const toggle = (value: string) => onChange(selected.includes(value) ? selected.filter((v) => v !== value) : [...selected, value]);

  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const stops = [...(panel.current?.querySelectorAll<HTMLInputElement>("input[data-stop]") ?? [])];
    const at = stops.indexOf(document.activeElement as HTMLInputElement);
    if (at < 0) return; // focus is on the Clear button: leave the arrows alone
    e.preventDefault();
    stops[Math.max(0, Math.min(stops.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
  };

  return (
    <Popover.Root
      open={open}
      onOpenChange={(next) => {
        if (next) setQuery("");
        setOpen(next);
      }}
    >
      <Popover.Trigger className={`ui-control w-full min-w-0 justify-between sm:w-auto sm:max-w-[230px] ${className}`} title={`${label}: ${text}`}>
        <span className="min-w-0 truncate">
          <span className="text-dim">{label}: </span>
          {text}
        </span>
        <Icon name="down" className="text-dim" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          ref={panel}
          className="app-ui ui-pop ui-pop-filter"
          sideOffset={6}
          collisionPadding={12}
          aria-label={label}
          onOpenAutoFocus={(e) => {
            e.preventDefault();
            search.current?.focus();
          }}
          onKeyDown={move}
        >
          <input
            ref={search}
            data-stop=""
            type="text"
            inputMode="search"
            autoComplete="off"
            spellCheck={false}
            className="ui-control w-full flex-none !px-3 pointer-coarse:text-base max-sm:text-base"
            placeholder={`Search ${lower}`}
            aria-label={`Search ${lower}`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="ui-filter-list ui-scroll">
            {shown.length === 0 ? (
              <p className="ui-caption px-2.5 py-2" role="status">No matches</p>
            ) : (
              shown.map((c) => (
                <label key={c.value} className="ui-option ui-check">
                  <input data-stop="" type="checkbox" checked={selected.includes(c.value)} onChange={() => toggle(c.value)} />
                  <span className="min-w-0 flex-1 truncate" title={c.label}>{c.label}</span>
                </label>
              ))
            )}
          </div>
          <Button
            variant="quiet"
            size="sm"
            className="flex-none"
            disabled={selected.length === 0}
            onClick={() => {
              onChange([]);
              search.current?.focus();
            }}
          >
            Clear
          </Button>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
