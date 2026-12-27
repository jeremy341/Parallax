// Adapted from loadout; see NOTICE.md.
const CONTROL_OR_SPACE = /[\u0000-\u0020\u007f-\u009f\\]/;

/** An absolute http(s) link with a host, written out. Never another scheme, "//host" or a backslash. */
export function isWebLink(url: string | null | undefined): url is string {
  const s = String(url ?? "").trim();
  if (!s || s.length > 2000 || CONTROL_OR_SPACE.test(s) || !/^https?:\/\/[^/?#]/i.test(s)) return false;
  try {
    return new URL(s).hostname !== "";
  } catch {
    return false;
  }
}
