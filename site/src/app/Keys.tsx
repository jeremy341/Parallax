// The command palette (Ctrl/Cmd+K), the "G then a letter" shortcuts and their help list (?). Mounted by the Shell.
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type MouseEvent } from "react";
import { APPEARANCES, canChooseAppearance, setAppearance } from "./appearance";
import { boardsHref, recapHref, navHref, profileHref, settingsHref } from "./api";
import { matches, PAGE_KEYS, shortcutFor, WAIT_MS, type PageKeyTarget } from "./shortcuts";

const OFF_KEY = "parallax.letter-keys";
const HELP_EVENT = "parallax:shortcuts";

export const showShortcuts = () => window.dispatchEvent(new Event(HELP_EVENT));

const lettersOn = () => {
  try {
    return localStorage.getItem(OFF_KEY) !== "off";
  } catch {
    return true;
  }
};

const hrefFor = (page: PageKeyTarget) => (page === "settings" ? settingsHref() : navHref(page));

/** Fields, and anything inside a dialog or popover, keep their keys. */
const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement && (target.isContentEditable || !!target.closest('input, textarea, select, [contenteditable], [role="dialog"], [role="combobox"], [role="listbox"], dialog'));

const MOD = () => (/Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl");

interface Item {
  id: string;
  label: string;
  kind: "Page" | "Action";
  run: () => void;
}

export function Keys({ go }: { go: (href: string) => void }) {
  const palette = useRef<HTMLDialogElement>(null);
  const help = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [letters, setLetters] = useState(true);
  const [mod, setMod] = useState("Ctrl");

  const openHelp = () => {
    palette.current?.close();
    if (!help.current?.open) help.current?.showModal();
  };

  useEffect(() => {
    setLetters(lettersOn());
    setMod(MOD());
    let waiting = 0;
    const down = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      // The palette's own chord closes it again.
      if (palette.current?.open && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        palette.current.close();
        return;
      }
      const found = shortcutFor(e, { typing: isTyping(e.target) || !!document.querySelector("dialog[open]"), waiting: waiting > 0, letters: lettersOn() });
      if (e.key !== "Shift") {
        window.clearTimeout(waiting);
        waiting = 0;
      }
      if (!found) return;
      e.preventDefault();
      if (found.do === "wait") waiting = window.setTimeout(() => (waiting = 0), WAIT_MS);
      else if (found.do === "go") go(hrefFor(found.page));
      else if (found.do === "help") openHelp();
      else {
        setQuery("");
        setActive(0);
        palette.current?.showModal();
      }
    };
    window.addEventListener("keydown", down);
    window.addEventListener(HELP_EVENT, openHelp);
    return () => {
      window.clearTimeout(waiting);
      window.removeEventListener("keydown", down);
      window.removeEventListener(HELP_EVENT, openHelp);
    };
  }, [go]);

  const items = (): Item[] => [
    ...PAGE_KEYS.map(([, page, label]): Item => ({ id: page, label, kind: "Page", run: () => go(hrefFor(page)) })),
    { id: "profile", label: "Profile", kind: "Page", run: () => go(profileHref()) },
    { id: "boards", label: "Friend boards", kind: "Page", run: () => go(boardsHref()) },
    { id: "recap", label: "Month and year recap", kind: "Page", run: () => go(recapHref()) },
    { id: "docs", label: "Documentation", kind: "Page", run: () => go("/docs/") },
    ...(canChooseAppearance() ? APPEARANCES : []).map(([id, label]): Item => ({ id: `appearance-${id}`, label: `${label} appearance`, kind: "Action", run: () => setAppearance(id) })),
    { id: "shortcuts", label: "Keyboard shortcuts", kind: "Action", run: openHelp },
  ];
  // Addresses are read when an item runs, and nothing is listed until the page is in a browser.
  const results = items().filter((item) => matches(query, `${item.label} ${item.kind}`));
  const at = results.length ? Math.min(active, results.length - 1) : -1;

  const run = (item: Item | undefined) => {
    if (!item) return;
    palette.current?.close();
    item.run();
  };
  const onKey = (e: ReactKeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!results.length) return;
      const next = (at + (e.key === "ArrowDown" ? 1 : results.length - 1)) % results.length;
      setActive(next);
      document.getElementById(`command-${results[next].id}`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      run(results[at]);
    }
  };
  /** A click on the dialog's own box is a click outside it. */
  const outside = (e: MouseEvent<HTMLDialogElement>) => {
    if (e.target === e.currentTarget) e.currentTarget.close();
  };
  const toggle = (on: boolean) => {
    setLetters(on);
    try {
      if (on) localStorage.removeItem(OFF_KEY);
      else localStorage.setItem(OFF_KEY, "off");
    } catch {
      // Storage is off: the choice lasts only for this tick box.
    }
  };

  return (
    <>
      <dialog ref={palette} className="app-palette" aria-label="Go to a page or run an action" onClick={outside}>
        <div className="palette-box">
          <input
            autoFocus
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="command-list"
            aria-autocomplete="list"
            aria-activedescendant={at >= 0 ? `command-${results[at].id}` : undefined}
            aria-label="Search pages and actions"
            placeholder="Go to a page or run an action"
            autoComplete="off"
            spellCheck={false}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActive(0);
            }}
            onKeyDown={onKey}
          />
          <ul id="command-list" role="listbox" aria-label="Pages and actions">
            {results.map((item, i) => (
              <li key={item.id} id={`command-${item.id}`} role="option" aria-selected={i === at} onPointerMove={() => setActive(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => run(item)}>
                <span>{item.label}</span>
                <small>{item.kind}</small>
              </li>
            ))}
          </ul>
          <p className="sr-only" role="status">{results.length === 1 ? "1 result" : `${results.length} results`}</p>
          {!results.length && <p className="palette-empty">Nothing matches.</p>}
        </div>
      </dialog>

      <dialog ref={help} className="app-palette" aria-labelledby="shortcuts-title" onClick={outside}>
        <div className="palette-box palette-help">
          <div className="palette-help-head">
            <h2 id="shortcuts-title" className="ui-widget-title">Keyboard shortcuts</h2>
            <button type="button" className="ui-link" onClick={() => help.current?.close()}>Close</button>
          </div>
          <dl>
            <div><dt><kbd>{mod}</kbd> <kbd>K</kbd></dt><dd>Search pages and actions</dd></div>
            <div><dt><kbd>?</kbd></dt><dd>This list</dd></div>
            {PAGE_KEYS.map(([letter, page, label]) => (
              <div key={page}><dt><kbd>G</kbd> then <kbd>{letter.toUpperCase()}</kbd></dt><dd>{label}</dd></div>
            ))}
            <div><dt><kbd>Esc</kbd></dt><dd>Close</dd></div>
          </dl>
          <label className="palette-switch"><input type="checkbox" checked={letters} onChange={(e) => toggle(e.target.checked)} /> Single-key shortcuts (<kbd>?</kbd> and <kbd>G</kbd>)</label>
        </div>
      </dialog>
    </>
  );
}
