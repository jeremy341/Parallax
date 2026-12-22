/**
 * A LOCAL DRAFT of the privacy choices (excluded folders, reading estimate).
 *
 * It lives in this app's localStorage and is NOT sent to the tracker: there is no IPC for exclusions or the reading
 * estimate yet (apps/desktop/CONTRACT.md). Nothing here changes how time is counted. Any screen that shows these
 * choices must say so (see PrivacyChoices.svelte).
 */

export const PRIVACY_DRAFT_KEY = 'parallax.privacy.draft';
export const PRIVACY_DRAFT_VERSION = 1;

/** The tracker keeps at most this many excluded folders (tracker/crates/core/src/exclude.rs, MAX_ROOTS). */
export const MAX_EXCLUDED_FOLDERS = 256;

/** Sanity limit for typed paths. Not a tracker limit. */
const MAX_PATH_CHARS = 1024;

export type PrivacyDraft = {
  version: typeof PRIVACY_DRAFT_VERSION;
  excludedFolders: string[];
  /** Draft value. The tracker's own setting is not read by the app yet. */
  readingEstimate: boolean;
};

/**
 * `loaded`: a valid draft was read from storage.
 * `default`: nothing was stored yet.
 * `reset`: something was stored but could not be read (corrupt JSON, wrong shape or version); defaults are shown.
 */
export type DraftStatus = 'default' | 'loaded' | 'reset';

export type AddFolderResult = { ok: true; path: string } | { ok: false; message: string };

const DEFAULTS: PrivacyDraft = {
  version: PRIVACY_DRAFT_VERSION,
  excludedFolders: [],
  readingEstimate: true
};

/** Trim, and drop trailing slashes or backslashes (but keep a bare root such as "/"). */
export function normalizeFolder(input: string): string {
  const trimmed = input.trim();
  const stripped = trimmed.replace(/[\\/]+$/, '');
  if (stripped === '' && trimmed !== '') return trimmed.slice(0, 1);
  return stripped;
}

/** Same folder for list purposes. Case-insensitive, because Windows and macOS paths usually are. */
export function folderKey(path: string): string {
  return normalizeFolder(path).toLowerCase();
}

function isDriveOrFsRoot(path: string): boolean {
  return /^[A-Za-z]:$/.test(path) || /^[\\/]+$/.test(path) || path === '';
}

/** Reads storage defensively. Anything unexpected becomes defaults, never a thrown error. */
function readStored(): { draft: PrivacyDraft; status: DraftStatus } {
  if (typeof localStorage === 'undefined') return { draft: { ...DEFAULTS }, status: 'default' };
  let raw: string | null;
  try {
    raw = localStorage.getItem(PRIVACY_DRAFT_KEY);
  } catch {
    return { draft: { ...DEFAULTS }, status: 'default' };
  }
  if (raw === null) return { draft: { ...DEFAULTS }, status: 'default' };

  try {
    const data: unknown = JSON.parse(raw);
    if (!data || typeof data !== 'object' || Array.isArray(data)) throw new Error('not an object');
    const v = data as Record<string, unknown>;
    if (v.version !== PRIVACY_DRAFT_VERSION) throw new Error('unknown version');
    if (!Array.isArray(v.excludedFolders) || typeof v.readingEstimate !== 'boolean') throw new Error('bad shape');

    const seen = new Set<string>();
    const folders: string[] = [];
    for (const item of v.excludedFolders) {
      if (typeof item !== 'string') continue;
      const p = normalizeFolder(item);
      if (!p || isDriveOrFsRoot(p) || p.length > MAX_PATH_CHARS || seen.has(folderKey(p))) continue;
      seen.add(folderKey(p));
      folders.push(p);
      if (folders.length >= MAX_EXCLUDED_FOLDERS) break;
    }
    return {
      draft: { version: PRIVACY_DRAFT_VERSION, excludedFolders: folders, readingEstimate: v.readingEstimate },
      status: 'loaded'
    };
  } catch {
    return { draft: { ...DEFAULTS }, status: 'reset' };
  }
}

class PrivacyDraftStore {
  private state = $state<PrivacyDraft>({ ...DEFAULTS });
  private loadStatus = $state<DraftStatus>('default');
  private error = $state<string | null>(null);

  constructor() {
    const { draft, status } = readStored();
    this.state = draft;
    this.loadStatus = status;
  }

  /** The current draft. Read it; change it only through the methods below. */
  get draft(): PrivacyDraft {
    return this.state;
  }

  /** How the draft was obtained at start-up. */
  get status(): DraftStatus {
    return this.loadStatus;
  }

  /** Set when the draft could not be written to storage. The change is still shown, for this window only. */
  get saveError(): string | null {
    return this.error;
  }

  get folderCount(): number {
    return this.state.excludedFolders.length;
  }

  get folderLimitReached(): boolean {
    return this.state.excludedFolders.length >= MAX_EXCLUDED_FOLDERS;
  }

  setReadingEstimate(on: boolean): void {
    this.state.readingEstimate = on;
    this.save();
  }

  /** Validates and adds a folder. Returns the message to show when it is refused. */
  addFolder(input: string): AddFolderResult {
    const path = normalizeFolder(input);
    if (path === '') return { ok: false, message: 'Type a folder path first.' };
    if (/[\r\n]/.test(input)) return { ok: false, message: 'Type one path on one line.' };
    if (path.length > MAX_PATH_CHARS) {
      return { ok: false, message: `That path is longer than ${MAX_PATH_CHARS} characters.` };
    }
    if (isDriveOrFsRoot(path)) {
      return { ok: false, message: 'A whole drive cannot be excluded. Type a folder inside it.' };
    }
    if (this.state.excludedFolders.some((p) => folderKey(p) === folderKey(path))) {
      return { ok: false, message: 'That folder is already in the list.' };
    }
    if (this.folderLimitReached) {
      return {
        ok: false,
        message: `The list holds ${MAX_EXCLUDED_FOLDERS} folders at most. Remove one before adding another.`
      };
    }
    this.state.excludedFolders.push(path);
    this.save();
    return { ok: true, path };
  }

  removeFolder(path: string): void {
    const key = folderKey(path);
    this.state.excludedFolders = this.state.excludedFolders.filter((p) => folderKey(p) !== key);
    this.save();
  }

  private save(): void {
    const payload: PrivacyDraft = {
      version: PRIVACY_DRAFT_VERSION,
      excludedFolders: [...this.state.excludedFolders],
      readingEstimate: this.state.readingEstimate
    };
    try {
      localStorage.setItem(PRIVACY_DRAFT_KEY, JSON.stringify(payload));
      this.error = null;
      this.loadStatus = 'loaded';
    } catch {
      this.error = 'This draft could not be saved in this app. It stays on screen until this window is closed.';
    }
  }
}

/** The one draft for this window. */
export const privacyDraft = new PrivacyDraftStore();
