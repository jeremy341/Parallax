/**
 * One shared view of the tracker daemon for every window. Reads `daemon://status` events plus an initial pull,
 * and turns the raw `DaemonStatus` into the words and actions the UI shows. No second source of truth.
 */
import {
  appInfo,
  daemonPause,
  daemonResume,
  daemonSetTracking,
  daemonSetWindowKinds, daemonSetPrograms, daemonDeletePrograms,
  daemonStart,
  daemonStatus,
  isMock,
  onDaemonStatus,
  readSignin,
  type AppInfo,
  type DaemonStatus,
  type PauseDuration
} from '$lib/ipc';
import { formatUntil } from '$lib/ui/format';
import { toast } from '$lib/ui/toasts.svelte';

export type Phase =
  | 'loading'
  | 'unknown' // the app could not even ask
  | 'unreadable' // something answered, or should have, and the app could not read it
  | 'missing' // tracker not installed
  | 'down' // installed, not running
  | 'update-required'
  | 'off'
  | 'paused'
  | 'error' // the tracker cannot save, or cannot read its tracking setting
  | 'rejected' // server refused this device's token
  | 'signed-out'
  | 'local'
  | 'tracking';

export type Tone = 'ok' | 'warn' | 'danger' | 'neutral';

export type IssueAction =
  | { kind: 'start-tracker'; label: string }
  | { kind: 'retry'; label: string }
  | { kind: 'sign-in'; label: string };

export type Issue = {
  id: string;
  tone: 'info' | 'warn' | 'danger';
  title: string;
  body: string;
  action?: IssueAction;
};

class DaemonStore {
  status = $state<DaemonStatus | null>(null);
  info = $state<AppInfo | null>(null);
  /** The app could not talk to its own Rust side. Not the same as "daemon is down". */
  ipcError = $state<string | null>(null);
  busy = $state(false);
  readonly mock = isMock;

  private started = false;
  private stop: (() => void) | null = null;

  phase = $derived.by<Phase>(() => {
    const s = this.status;
    if (!s) return this.ipcError ? 'unknown' : 'loading';
    if (s.problem) return 'unreadable';
    if (!s.installed && !s.reachable) return 'missing';
    if (!s.reachable) return 'down';
    if (s.update_required) return 'update-required';
    if (s.save_error) return 'error';
    if (s.tracking_off) return 'off';
    if (s.paused_until != null) return 'paused';
    if (s.tracking_error) return 'error';
    if (s.token_rejected) return 'rejected';
    if (s.local_only) return 'local';
    if (s.username == null) return 'signed-out';
    return 'tracking';
  });

  /** Short label for the status line and the titlebar chip. */
  headline = $derived.by(() => {
    const s = this.status;
    switch (this.phase) {
      case 'loading':
        return 'Checking the tracker';
      case 'unknown':
        return 'Status unavailable';
      case 'unreadable':
        return 'Cannot read the tracker';
      case 'missing':
        return 'Tracker not installed';
      case 'down':
        return 'Tracker not running';
      case 'update-required':
        return 'Update required';
      case 'off':
        return 'Tracking off';
      case 'paused':
        return `Paused until ${formatUntil(s!.paused_until!)}`;
      case 'error':
        return 'Tracking problem';
      case 'rejected':
        return 'Sign-in rejected';
      case 'signed-out':
        return 'Not signed in';
      case 'local':
        return 'Tracking locally';
      default:
        return 'Tracking';
    }
  });

  /** One honest sentence under the headline. */
  detail = $derived.by(() => {
    switch (this.phase) {
      case 'loading':
        return '';
      case 'unknown':
        return this.ipcError ?? 'The app could not read the tracker.';
      case 'unreadable':
        return `Whether it is tracking is not known. ${this.status!.problem}`;
      case 'missing':
        return 'Parallax cannot find the tracker on this computer, so nothing is being tracked.';
      case 'down':
        return 'The tracker is not running, so nothing is being tracked.';
      case 'update-required':
        return 'This version is too old to track. Nothing is tracked until it is updated.';
      case 'off':
        return 'No time is tracked while this is off.';
      case 'paused':
        return 'No time is tracked while paused. A commit made in that time is dropped.';
      case 'error':
        return this.status?.save_error
          ? `Can't save, ${this.status.save_error}. Nothing new is on disk until this is fixed.`
          : 'The tracker could not read or save its tracking setting.';
      case 'rejected':
        return 'The server no longer accepts this device. Time is not being uploaded.';
      case 'signed-out':
        return readSignin(this.status?.signin).kind === 'waiting'
          ? 'Waiting for you to type the code and approve the sign-in in your browser.'
          : 'Not signed in, so nothing can be uploaded.';
      case 'local':
        return 'Time stays on this device. Nothing is uploaded.';
      default:
        return this.status?.upload_error
          ? 'Tracking on this device. The last upload failed.'
          : 'Tracking on this device and uploading to your account.';
    }
  });

  tone = $derived.by<Tone>(() => {
    switch (this.phase) {
      case 'tracking':
        return 'ok';
      case 'local':
      case 'paused':
      case 'off':
      case 'loading':
      case 'signed-out':
        return 'neutral';
      case 'update-required':
      case 'down':
      case 'missing':
      case 'error':
      case 'rejected':
      case 'unknown':
      case 'unreadable':
        return 'danger';
      default:
        return 'neutral';
    }
  });

  /** True while the tracker is actually recording. */
  recording = $derived(this.phase === 'tracking' || this.phase === 'local' || this.phase === 'signed-out');

  /** Everything the user should know about, worst first. The global banner and the tray render this. */
  issues = $derived.by<Issue[]>(() => {
    const s = this.status;
    const out: Issue[] = [];
    if (!s) {
      if (this.ipcError) {
        out.push({
          id: 'ipc',
          tone: 'danger',
          title: 'The app cannot read the tracker',
          body: this.ipcError,
          action: { kind: 'retry', label: 'Try again' }
        });
      }
      return out;
    }
    if (s.problem) {
      out.push({
        id: 'unreadable',
        tone: 'danger',
        title: 'The app cannot read the tracker',
        body: s.problem,
        action: { kind: 'retry', label: 'Try again' }
      });
    } else if (!s.installed && !s.reachable) {
      out.push({
        id: 'missing',
        tone: 'danger',
        title: 'The tracker is not installed',
        body: 'Parallax cannot find parallaxd in its install folder, so nothing is being tracked. Reinstall Parallax to restore it.'
      });
    } else if (!s.reachable) {
      out.push({
        id: 'down',
        tone: 'danger',
        title: 'The tracker is not running',
        body: 'No time is being tracked. Closing this app never stops the tracker, but it can stop on its own or after a restart.',
        action: { kind: 'start-tracker', label: 'Start tracker' }
      });
    }
    if (s.reachable && s.update_required) {
      const min = s.update_min_version ? ` ${s.update_min_version}` : '';
      const latest = s.update_latest_version ? ` The latest version is ${s.update_latest_version}.` : '';
      out.push({
        id: 'update-required',
        tone: 'danger',
        title: 'Update required',
        body: `Version ${s.version ?? 'unknown'} is older than the minimum${min} and cannot track.${latest}`,
        action: { kind: 'retry', label: 'Check again' }
      });
    } else if (s.update) {
      out.push({
        id: 'update',
        tone: 'info',
        title: s.update_latest_version ? `Version ${s.update_latest_version} is available` : 'An update is available',
        body: s.update
      });
    }
    if (s.reachable && s.token_rejected) {
      out.push({
        id: 'rejected',
        tone: 'danger',
        title: 'The server rejected this device',
        body: 'Its sign-in is no longer valid, so time is not being uploaded. Sign in again to continue.',
        action: { kind: 'sign-in', label: 'How to sign in again' }
      });
    }
    if (s.reachable && s.save_error) {
      out.push({
        id: 'save-error',
        tone: 'danger',
        title: `Can't save, ${s.save_error}`,
        body: 'What the tracker records is held in memory and written once saving works again. It is lost if the tracker stops before then.'
      });
    }
    if (s.reachable && s.tracking_error) {
      out.push({
        id: 'tracking-error',
        tone: 'danger',
        title: 'The tracking setting could not be saved',
        body: 'The tracker could not read or save it, so a change may not have taken effect. Check the status after changing it.'
      });
    }
    if (s.reachable && s.upload_error && !s.token_rejected) {
      out.push({
        id: 'upload-error',
        tone: 'warn',
        title: 'The last upload failed',
        body: s.upload_error
      });
    }
    if (s.reachable && s.username == null && !s.local_only && !s.token_rejected) {
      out.push({
        id: 'signed-out',
        tone: 'info',
        title: 'You are not signed in',
        body: 'Nothing can be uploaded until you sign in.',
        action: { kind: 'sign-in', label: 'How to sign in' }
      });
    }
    return out;
  });

  /** Start listening. Safe to call more than once; returns a cleanup function. */
  connect(): () => void {
    if (this.started) return () => {};
    this.started = true;
    let cancelled = false;
    void this.refresh();
    void appInfo()
      .then((i) => (this.info = i))
      .catch(() => {});
    void onDaemonStatus((s) => {
      this.status = s;
      this.ipcError = null;
    }).then((un) => {
      if (cancelled) un();
      else this.stop = un;
    });
    return () => {
      cancelled = true;
      this.stop?.();
      this.stop = null;
      this.started = false;
    };
  }

  async refresh(): Promise<void> {
    try {
      this.status = await daemonStatus();
      this.ipcError = null;
    } catch (e) {
      this.ipcError = e instanceof Error ? e.message : 'The app could not read the tracker.';
    }
  }

  private async run(fn: () => Promise<DaemonStatus>, failTitle: string): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      this.status = await fn();
      return true;
    } catch (e) {
      toast.error(failTitle, e instanceof Error ? e.message : undefined);
      return false;
    } finally {
      this.busy = false;
    }
  }

  pause(d: PauseDuration) {
    return this.run(() => daemonPause(d), 'Could not pause tracking');
  }

  resume() {
    return this.run(() => daemonResume(), 'Could not resume tracking');
  }

  setTracking(on: boolean) {
    return this.run(() => daemonSetTracking(on), on ? 'Could not turn tracking on' : 'Could not turn tracking off');
  }

  setWindowKinds(on: boolean) {
    return this.run(() => daemonSetWindowKinds(on), 'Could not change what is noted about windows');
  }

  setPrograms(on: boolean) {
    return this.run(() => daemonSetPrograms(on), 'Could not change what is kept about programs');
  }

  deletePrograms() {
    return this.run(() => daemonDeletePrograms(), 'Could not delete what was kept');
  }

  startTracker() {
    return this.run(() => daemonStart(), 'Could not start the tracker');
  }

  /** Run the action attached to an issue. `signIn` is supplied by the caller because routing differs per window. */
  async act(a: IssueAction, signIn: () => void) {
    switch (a.kind) {
      case 'start-tracker':
        return this.startTracker();
      case 'retry':
        return this.refresh();
      case 'sign-in':
        return signIn();
    }
  }
}

export const daemon = new DaemonStore();
