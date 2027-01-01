// The README cards a public profile offers: /card/{username}/{card}.svg.

export const CARDS = [
  { id: "totals", name: "Totals", alt: "coding time" },
  { id: "languages", name: "Languages", alt: "top languages" },
  { id: "year", name: "Last year", alt: "last year" },
] as const;
export type CardId = (typeof CARDS)[number]["id"];

export const CARD_THEMES = [["auto", "Follows reader"], ["light", "Light"], ["dark", "Dark"]] as const;
export type CardTheme = (typeof CARD_THEMES)[number][0];

/** A card is offered only while what it shows is switched on. */
export const offeredCards = (shows: { languages: boolean; activity: boolean }) =>
  CARDS.filter((c) => (c.id !== "languages" || shows.languages) && (c.id !== "year" || shows.activity));

export function cardCode(origin: string, username: string, card: CardId, theme: CardTheme) {
  const url = `${origin}/card/${encodeURIComponent(username)}/${card}.svg${theme === "auto" ? "" : `?theme=${theme}`}`;
  const alt = `${username}'s ${CARDS.find((c) => c.id === card)!.alt} on Parallax`;
  return { url, markdown: `![${alt}](${url})`, html: `<img src="${url}" alt="${alt}">` };
}
