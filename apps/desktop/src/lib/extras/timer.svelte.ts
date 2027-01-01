// The timer as a page or the floating window shows it: the state from the app, with the seconds counted on in between.
import { onTimerState, timerState } from '$lib/ipc';
import type { TimerState } from './types';

export class TimerView {
	state = $state.raw<TimerState | null>(null);
	error = $state<string | null>(null);
	private at = 0;
	private now = $state(0);

	/** Time of the running phase, now. */
	elapsed = $derived(this.state ? this.state.elapsed_ms + (this.state.running ? Math.max(0, this.now - this.at) : 0) : 0);
	/** What the big figure says: what is left, or how long it has run. */
	shown = $derived(this.state?.target_ms != null ? Math.max(0, this.state.target_ms - this.elapsed) : this.elapsed);

	accept(next: TimerState) {
		this.state = next;
		this.at = this.now = performance.now();
		this.error = null;
	}

	async refresh() {
		try {
			this.accept(await timerState());
		} catch (error) {
			this.error = error instanceof Error ? error.message : 'The timer could not be read.';
		}
	}

	/** Call once; returns the cleanup. */
	connect(): () => void {
		const listening = onTimerState((s) => this.accept(s));
		const clock = setInterval(() => {
			this.now = performance.now();
			// The app ends a phase on its own; ask again when it is due.
			if (this.state?.running && this.state.target_ms != null && this.elapsed >= this.state.target_ms) void this.refresh();
		}, 500);
		void this.refresh();
		return () => {
			clearInterval(clock);
			void listening.then((stop) => stop());
		};
	}
}

/** "24:59", or "1:02:03" from an hour on. */
export function clockText(ms: number): string {
	const total = Math.ceil(ms / 1000);
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const two = (n: number) => String(n).padStart(2, '0');
	return h ? `${h}:${two(m)}:${two(total % 60)}` : `${two(m)}:${two(total % 60)}`;
}

export const phaseName = (s: TimerState) =>
	s.mode === 'countdown' ? 'Countdown' : s.mode === 'up' ? 'Counting up' : s.phase === 'focus' ? 'Focus' : s.phase === 'break' ? 'Break' : 'Long break';
