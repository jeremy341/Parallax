/** One shared view of the screen recorder for every window: `recording://status` events plus an initial pull. */
import {
  onRecordingStatus,
  recordingDiscard,
  recordingDismiss,
  recordingHold,
  recordingPause,
  recordingResume,
  recordingSave,
  recordingSetSettings,
  recordingStart,
  recordingStatus,
  recordingStop
} from '$lib/ipc';
import { bufferedNow, gapNow, gapWords, keepingWords } from '$lib/recording/words';
import type { RecorderSettings, RecordingStatus } from '$lib/recording/types';
import { toast } from '$lib/ui/toasts.svelte';

/** How long the answer to a save stays on the screen. The shortcut has no other way to answer. */
const SAVED_MS = 6_000;

class RecorderStore {
  status = $state.raw<RecordingStatus | null>(null);
  /** The app could not ask its own Rust side, so whether something is being recorded is not known. */
  error = $state<string | null>(null);
  busy = $state(false);

  /** When `status` arrived, and the time now, on a clock that wall-clock changes do not move. */
  private received = 0;
  private now = $state(0);
  private savedAt = $state<number | null>(null);
  private clock: ReturnType<typeof setInterval> | undefined;

  active = $derived(this.status?.active ?? null);
  ended = $derived(this.status?.ended ?? null);
  private since = $derived(Math.max(0, this.now - this.received));
  gap = $derived(this.status ? gapNow(this.status, this.since) : null);
  gapWords = $derived(this.status && this.gap ? gapWords(this.status, this.gap) : null);
  buffered = $derived(this.status ? bufferedNow(this.status, this.since) : 0);
  keeping = $derived(this.status ? keepingWords(this.status) : null);
  holding = $derived(this.active?.keeping.some((k) => k.kind === 'manual') ?? false);
  /** How the last save went, for a few seconds after it. */
  justSaved = $derived(this.savedAt !== null && this.now - this.savedAt < SAVED_MS ? (this.status?.saved ?? null) : null);

  phase = $derived.by(() => {
    if (!this.status) return this.error ? 'unknown' : 'loading';
    if (!this.active) return 'off';
    return this.active.paused ? 'paused' : 'on';
  });

  connect(): () => void {
    const listening = onRecordingStatus((s) => this.accept(s));
    const shown = () => {
      this.now = performance.now();
      this.tick();
    };
    document.addEventListener('visibilitychange', shown);
    void this.refresh();
    return () => {
      document.removeEventListener('visibilitychange', shown);
      clearInterval(this.clock);
      this.clock = undefined;
      void listening.then((stop) => stop());
    };
  }

  /** The clock runs only while something on a visible page counts: the buffer, or the answer to a save. */
  private tick() {
    const counting = !document.hidden && (this.active !== null || this.justSaved !== null);
    if (counting && this.clock === undefined) {
      this.clock = setInterval(() => {
        this.now = performance.now();
        this.tick();
      }, 500);
    } else if (!counting && this.clock !== undefined) {
      clearInterval(this.clock);
      this.clock = undefined;
    }
  }

  async refresh() {
    try {
      this.accept(await recordingStatus());
    } catch (e) {
      this.error = message(e);
    }
  }

  start = (source: string) => this.run('Could not turn the replay buffer on', () => recordingStart(source));
  pause = () => this.run('Could not pause the recording', recordingPause);
  resume = () => this.run('Could not resume the recording', recordingResume);
  stop = () => this.run('Could not turn the replay buffer off', recordingStop);
  save = () => this.run('Nothing was saved', recordingSave);
  hold = (on: boolean) => this.run('Could not change what is kept', () => recordingHold(on));
  discard = () => this.run('Could not delete the buffer', recordingDiscard);
  set = (settings: RecorderSettings) => this.run('Could not save the settings', () => recordingSetSettings(settings));
  dismiss = () => this.run('Could not close the message', recordingDismiss);

  accept(status: RecordingStatus) {
    if (this.status && status.rev < this.status.rev) return;
    this.received = this.now = performance.now();
    if (this.status && (status.saved?.count ?? 0) > (this.status.saved?.count ?? 0)) this.savedAt = this.now;
    this.status = status;
    this.error = null;
    this.tick();
  }

  private async run(failed: string, action: () => Promise<RecordingStatus>): Promise<boolean> {
    this.busy = true;
    try {
      this.accept(await action());
      return true;
    } catch (e) {
      toast.error(failed, message(e));
      return false;
    } finally {
      this.busy = false;
    }
  }
}

const message = (e: unknown) => (e instanceof Error ? e.message : 'The app could not complete that.');

export const recorder = new RecorderStore();
