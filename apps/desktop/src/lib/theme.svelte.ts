/**
 * Theme store. `mode` is the user's choice ('system' | 'light' | 'dark'), `resolved` is what is on screen.
 * app.html sets `data-theme` before first paint; this keeps it in sync and follows the OS live in 'system'.
 * Settings -> Appearance binds to `theme.mode` / `theme.setMode()`.
 */
export type ThemeMode = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

const KEY = 'parallax.theme';

function readMode(): ThemeMode {
  try {
    const v = localStorage.getItem(KEY);
    if (v === 'light' || v === 'dark' || v === 'system') return v;
  } catch {
    /* storage unavailable: fall through */
  }
  return 'system';
}

class ThemeStore {
  mode = $state<ThemeMode>('system');
  systemDark = $state(false);
  readonly resolved: ResolvedTheme = $derived(
    this.mode === 'system' ? (this.systemDark ? 'dark' : 'light') : this.mode
  );
  private started = false;

  /** Idempotent. Called once from the root layout (or lazily on first setMode). */
  init() {
    if (this.started || typeof window === 'undefined') return;
    this.started = true;
    this.mode = readMode();
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    this.systemDark = mq.matches;
    mq.addEventListener('change', (e) => {
      this.systemDark = e.matches;
      this.apply();
    });
    // The tray window is its own webview: follow a choice made in the main window without a reload.
    window.addEventListener('storage', (e) => {
      if (e.key !== KEY && e.key !== null) return;
      this.mode = readMode();
      this.apply();
    });
    this.apply();
  }

  setMode(mode: ThemeMode) {
    this.init();
    this.mode = mode;
    try {
      localStorage.setItem(KEY, mode);
    } catch {
      /* not persisted */
    }
    this.apply();
  }

  private apply() {
    if (typeof document === 'undefined') return;
    const r = this.mode === 'system' ? (this.systemDark ? 'dark' : 'light') : this.mode;
    document.documentElement.setAttribute('data-theme', r);
  }
}

export const theme = new ThemeStore();
if (typeof window !== 'undefined') theme.init();
