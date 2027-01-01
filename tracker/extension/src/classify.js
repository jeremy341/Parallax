// Only the returned `{kind, port?}` and a site's category are ever sent anywhere, never the URL or host name.

const DEFAULT_PORT = { 'http:': 80, 'https:': 443 };

function isLocalHost(hostname) {
  return (
    hostname === 'localhost' ||
    hostname.endsWith('.localhost') ||
    hostname === '[::1]' ||
    hostname === '0.0.0.0' ||
    /^127(\.\d{1,3}){3}$/.test(hostname)
  );
}

// The one list of documentation sites. The manifest's optional host permissions name the same, over https only.
export const DOCS_HOSTS = new Set(['docs.rs', 'doc.rust-lang.org', 'developer.mozilla.org', 'learn.microsoft.com', 'docs.python.org', 'developer.apple.com', 'docs.github.com']);

// What a site is for, by its exact host name (tracker/docs/window-kinds.md). A site with several uses is left out, so
// github.com and atlassian.net are: the tracker tells a pull request by its title.
const SITES = {
  video: ['youtube.com', 'www.youtube.com', 'm.youtube.com', 'www.twitch.tv', 'www.netflix.com', 'vimeo.com', 'www.dailymotion.com'],
  social: ['x.com', 'twitter.com', 'www.reddit.com', 'old.reddit.com', 'www.facebook.com', 'www.instagram.com', 'www.tiktok.com', 'www.linkedin.com', 'bsky.app', 'mastodon.social', 'news.ycombinator.com'],
  game: ['store.steampowered.com', 'lichess.org', 'www.chess.com'],
  chat: ['discord.com', 'app.slack.com', 'web.whatsapp.com', 'web.telegram.org', 'www.messenger.com', 'teams.microsoft.com'],
  deploying: ['vercel.com', 'app.netlify.com', 'railway.com', 'dashboard.render.com', 'dashboard.heroku.com'],
  planning: ['linear.app', 'trello.com'],
  design: ['www.figma.com'],
  meeting: ['meet.google.com', 'app.zoom.us'],
  mail: ['mail.google.com', 'outlook.live.com', 'outlook.office.com', 'mail.proton.me', 'app.fastmail.com'],
};
export const SITE_CATEGORIES = new Map(Object.entries(SITES).flatMap(([category, hosts]) => hosts.map((host) => [host, category])));

// `rules` are the person's own, from the app: they come before the list, and cover a site's subdomains.
export function categoryOf(rawUrl, rules = []) {
  let url;
  try {
    url = new URL(rawUrl);
  } catch {
    return undefined;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return undefined;
  const host = url.hostname.toLowerCase();
  const own = rules.find((r) => typeof r?.site === 'string' && (host === r.site || host.endsWith(`.${r.site}`)));
  return own ? own.label : SITE_CATEGORIES.get(host);
}

export function isReportableTab(tab) {
  return Boolean(tab?.url) && !tab.incognito;
}

export function classify(rawUrl, { context = false } = {}) {
  let url;
  try {
    url = new URL(rawUrl);
  } catch {
    return { kind: 'other' };
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return { kind: 'other' };
  if (!isLocalHost(url.hostname.toLowerCase())) {
    return context && DOCS_HOSTS.has(url.hostname.toLowerCase()) ? { kind: 'docs' } : { kind: 'other' };
  }
  const port = url.port ? Number(url.port) : DEFAULT_PORT[url.protocol];
  return { kind: 'local', port };
}
