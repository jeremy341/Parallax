/** One shared view of the screen recorder for every window: `recording://status` events plus an initial pull. */
import { onRecordingStatus, recordingDismiss, recordingPause, recordingResume, recordingStart, recordingStatus, recordingStop } from '$lib/ipc';
import { capturedNow, gapNow } from '$lib/recording/words';
import type { RecordingStatus } from '$lib/recording/types';
import { toast } from '$lib/ui/toasts.svelte';

class RecorderStore {
  status = $state.raw<RecordingStatus | null>(null);
  /** The app could not ask its own Rust side, so whether something is being recorded is not known. */
  error = $state<string | null>(null);
  busy = $state(false);

  /** When `status` arrived, and the time now, on a clock that wall-clock changes do not move. */
  private received = 0;
  private now = $state(0);

  active = $derived(this.status?.active ?? null);
  ended = $derived(this.status?.ended ?? null);
  private since = $derived(Math.max(0, this.now - this.received));
  gap = $derived(this.status ? gapNow(this.status, this.since) : null);
  captured = $derived(this.status ? capturedNow(this.status, this.since) : 0);

  phase = $derived.by(() => {
    if (!this.status) return this.error ? 'unknown' : 'loading';
    if (!this.active) return 'off';
    return this.active.paused_by ? 'paused' : 'on';
  });

  connect(): () => void {
    const clock = setInterval(() => {
      if (this.active) this.now = performance.now();
    }, 500);
    const listening = onRecordingStatus((s) => this.accept(s));
    void this.refresh();
    return () => {
      clearInterval(clock);
      void listening.then((stop) => stop());
    };
  }

  async refresh() {
    try {
      this.accept(await recordingStatus());
    } catch (e) {
      this.error = message(e);
    }
  }

  start = (source: string) => this.run('Could not start the recording', () => recordingStart(source));
  pause = () => this.run('Could not pause the recording', recordingPause);
  resume = () => this.run('Could not resume the recording', recordingResume);
  stop = () => this.run('Could not stop the recording', recordingStop);
  dismiss = () => this.run('Could not close the message', recordingDismiss);

  accept(status: RecordingStatus) {
    if (this.status && status.rev < this.status.rev) return;
    this.received = this.now = performance.now();
    this.status = status;
    this.error = null;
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
