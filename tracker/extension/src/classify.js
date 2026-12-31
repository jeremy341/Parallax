// Only the returned `{kind, port?}` is ever sent anywhere, never the URL.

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
