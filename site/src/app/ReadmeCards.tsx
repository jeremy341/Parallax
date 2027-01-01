// Settings, "README card": pick a card and a theme, see it, copy it.
import { useState } from "react";
import { isDemo } from "./api";
import { cardCode, CARD_THEMES, offeredCards, type CardId, type CardTheme } from "./cards";
import { useOwn } from "./own";
import { sampleSharing } from "./settings-sample";
import type { Sharing } from "./sharing";
import { Button } from "./ui/Button";
import { SegmentedControl } from "./ui/SegmentedControl";

export function ReadmeCards({ username, isPublic }: { username: string; isPublic: boolean }) {
  const { data, failed } = useOwn<Sharing>("/api/app/sharing", sampleSharing);
  const [picked, setCard] = useState<CardId>("totals");
  const [theme, setTheme] = useState<CardTheme>("auto");
  const [note, setNote] = useState("");

  if (!isPublic) return <p className="text-dim">Cards work only for a public profile. Make yours public under Profile.</p>;
  if (failed) return <p className="ui-caption" role="alert">Couldn't load the cards.</p>;
  if (!data) return <p className="ui-caption">Loading…</p>;

  const cards = offeredCards(data);
  const card = cards.find((c) => c.id === picked) ?? cards[0];
  const code = cardCode(typeof window === "undefined" ? "" : window.location.origin, username, card.id, theme);

  async function copy(text: string, what: string) {
    try {
      await navigator.clipboard.writeText(text);
      setNote(`Copied the ${what}.`);
    } catch {
      setNote("Couldn't copy. Select the text and copy it.");
    }
  }

  return (
    <div className="grid min-w-0 gap-3">
      <div className="flex flex-wrap gap-2">
        <SegmentedControl label="Card" value={card.id} options={cards.map((c) => [c.id, c.name] as const)} onChange={setCard} />
        <SegmentedControl label="Colours" value={theme} options={CARD_THEMES} onChange={setTheme} />
      </div>
      {isDemo() ? <p className="text-dim">The picture shows here when you are signed in.</p>
        : <img className="h-auto max-w-full" src={code.url} alt={`Preview of the ${card.name} card`} />}
      {([["Markdown", code.markdown], ["HTML", code.html]] as const).map(([label, text]) => (
        <div key={label} className="flex flex-wrap items-center gap-2">
          <input className="ui-control ui-mono min-w-0 flex-1 basis-[200px]" readOnly value={text} aria-label={label} onFocus={(e) => e.currentTarget.select()} />
          <Button size="sm" onClick={() => void copy(text, label)}>Copy {label}</Button>
        </div>
      ))}
      <p className="ui-caption" role="status">{note}</p>
    </div>
  );
}
