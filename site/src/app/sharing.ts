// What the public profile shows, and one project shared by link.

export interface ProfileLink { label: string; url: string; host?: string }

/** GET /api/app/sharing. */
export interface Sharing {
  projects: boolean;
  languages: boolean;
  activity: boolean;
  streak: boolean;
  ai_tools: boolean;
  links: ProfileLink[];
}

/** GET /api/app/shares. */
export interface Share { project: string; url: string; token: string }

/** GET /api/app/share?p=. */
export interface SharedProject {
  name: string;
  counted_s: number;
  last_active: string | null;
  from: string;
  to: string;
  days: { date: string; counted_s: number }[];
  languages: { name: string; seconds: number }[];
}

/** The links to save from what is in the fields: empty ones dropped, `https://` added where no scheme was typed, and
    the label kept for an address that did not change. */
export function linksToSave(typed: readonly string[], before: readonly ProfileLink[]): ProfileLink[] {
  return typed.map((t) => t.trim()).filter(Boolean).map((t) => {
    const url = /^[a-z][a-z0-9+.-]*:/i.test(t) ? t : `https://${t}`;
    return { label: before.find((l) => l.url === url)?.label ?? "", url };
  });
}

/** What a visitor of a public profile sees, in words. Totals and the kinds of work are always there. */
export function othersSee(s: Sharing): string[] {
  return [
    "your name",
    "your counted time today, this week and in all",
    "kinds of work",
    s.activity && "the last 30 days",
    s.streak && "your days in a row",
    s.projects && "your projects",
    s.languages && "your languages",
    s.ai_tools && "your AI tools",
    s.links.length > 0 && "your links",
  ].filter((part): part is string => Boolean(part));
}
