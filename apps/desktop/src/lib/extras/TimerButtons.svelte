<script lang="ts">
	// Start, pause, resume, stop and skip a break, for the timer's page and the floating window.
	import { Button, toast } from '$lib/ui';
	import { timerPause, timerResume, timerSkip, timerStart, timerStop } from '$lib/ipc';
	import type { TimerView } from './timer.svelte';
	import type { TimerMode, TimerState } from './types';

	let { view, mode, small = false }: { view: TimerView; mode: TimerMode; small?: boolean } = $props();
	const size = $derived(small ? ('sm' as const) : ('md' as const));

	async function run(act: () => Promise<TimerState>) {
		try {
			view.accept(await act());
		} catch (error) {
			toast.error('Could not change the timer', error instanceof Error ? error.message : undefined);
		}
	}
</script>

<div class="buttons">
	{#if !view.state?.mode}
		<Button {size} variant="primary" icon="play" onclick={() => void run(() => timerStart(mode))}>Start</Button>
	{:else}
		{#if view.state.running}
			<Button {size} icon="pause" onclick={() => void run(timerPause)}>Pause</Button>
		{:else}
			<Button {size} variant="primary" icon="play" onclick={() => void run(timerResume)}>{view.state.elapsed_ms ? 'Resume' : 'Start'}</Button>
		{/if}
		{#if view.state.mode === 'pomodoro' && view.state.phase !== 'focus'}
			<Button {size} onclick={() => void run(timerSkip)}>Skip break</Button>
		{/if}
		<Button {size} icon="stop" onclick={() => void run(timerStop)}>Stop</Button>
	{/if}
</div>

<style>
	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-2);
	}
</style>
