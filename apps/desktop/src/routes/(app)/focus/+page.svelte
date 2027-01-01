<script lang="ts">
	// The focus timer. It runs in the app and changes nothing in counted time.
	import { onMount } from 'svelte';
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import { duration, longDate } from '$lib/data/format';
	import { timerSetLengths } from '$lib/ipc';
	import { daemon } from '$lib/stores/daemon.svelte';
	import { Card, ErrorState, PageHeader, Skeleton, Tabs, Toggle, toast } from '$lib/ui';
	import TimerButtons from '$lib/extras/TimerButtons.svelte';
	import { clockText, phaseName, TimerView } from '$lib/extras/timer.svelte';
	import type { TimerLengths, TimerMode } from '$lib/extras/types';

	const view = new TimerView();
	let chosen = $state<TimerMode>('pomodoro');

	onMount(() => view.connect());

	const timer = $derived(view.state);
	const mode = $derived(timer?.mode ?? chosen);
	const idle = $derived(timer?.mode == null);
	const preview = $derived(
		!timer ? 0 : mode === 'up' ? 0 : (mode === 'countdown' ? timer.lengths.countdown_min : timer.lengths.focus_min) * 60_000
	);
	const figure = $derived(idle ? clockText(preview) : clockText(view.shown));
	const labels = $derived(daemon.status?.window_kinds);

	const rows = $derived(
		(timer?.history ?? []).map((d) => ({
			key: d.date,
			label: longDate(d.date),
			value: d.focus_s,
			note: `${d.blocks} ${d.blocks === 1 ? 'block' : 'blocks'} finished`
		}))
	);

	const LENGTHS: { key: Exclude<keyof TimerLengths, 'hint'>; label: string; max: number }[] = [
		{ key: 'countdown_min', label: 'Countdown', max: 600 },
		{ key: 'focus_min', label: 'Focus block', max: 600 },
		{ key: 'break_min', label: 'Break', max: 600 },
		{ key: 'long_break_min', label: 'Long break', max: 600 },
		{ key: 'long_every', label: 'Long break every', max: 12 }
	];

	async function set(next: Partial<TimerLengths>) {
		if (!timer) return;
		try {
			view.accept(await timerSetLengths({ ...timer.lengths, ...next }));
		} catch (error) {
			toast.error('Could not change that', error instanceof Error ? error.message : undefined);
		}
	}

	function length(event: Event, key: Exclude<keyof TimerLengths, 'hint'>, max: number) {
		const input = event.currentTarget as HTMLInputElement;
		const value = Math.round(Number(input.value));
		if (value >= 1 && value <= max) void set({ [key]: value });
		else input.value = String(timer?.lengths[key] ?? 1);
	}
</script>

<svelte:head><title>Focus · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Focus" description="A timer for your own blocks of work. It changes nothing in counted time." />

	{#if view.error && !timer}
		<ErrorState title="Could not read the timer" message={view.error} onretry={() => void view.refresh()} />
	{:else if !timer}
		<Skeleton height="220px" />
	{:else}
		<Card>
			<div class="top">
				{#if idle}
					<Tabs
						label="Timer kind"
						variant="segmented"
						items={[
							{ id: 'pomodoro', label: 'Pomodoro' },
							{ id: 'countdown', label: 'Countdown' },
							{ id: 'up', label: 'Count up' }
						]}
						bind:value={chosen}
					/>
				{:else}
					<p class="phase">{phaseName(timer)}{timer.paused ? ', paused' : ''}</p>
				{/if}
				<p class="figure num" role="timer" aria-label="{idle ? 'Length' : phaseName(timer)} {figure}">{figure}</p>
				<TimerButtons {view} mode={chosen} />
				<p class="today">
					Today: {duration(timer.today.focus_s)} of focus, {timer.today.blocks} {timer.today.blocks === 1 ? 'block' : 'blocks'} finished.
				</p>
			</div>
		</Card>

		<Card title="Lengths" description="Minutes. A break starts by itself after a focus block; the next block waits for you.">
			<div class="lengths">
				{#each LENGTHS as l (l.key)}
					<label>
						<span>{l.label}</span>
						<input type="number" min="1" max={l.max} value={timer.lengths[l.key]} onchange={(e) => length(e, l.key, l.max)} />
					</label>
				{/each}
			</div>
		</Card>

		<Card title="Hint">
			<Toggle
				label="Tell me when I drift"
				description={labels === true
					? 'One notice per focus block when a game, video or social window has been in front for 2 minutes. Nothing is blocked.'
					: 'Needs window labels, which are off. Turn them on in Settings, under Privacy.'}
				checked={timer.lengths.hint}
				disabled={labels !== true && !timer.lengths.hint}
				onchange={(on) => void set({ hint: on })}
			/>
		</Card>

		<Card title="Focus by day" description="Kept on this computer. The last 14 days with any focus time.">
			<SeriesList {rows} empty="No focus time yet." />
		</Card>
	{/if}
</div>

<style>
	.page {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
	}
	.top {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--s-3);
	}
	.phase {
		color: var(--muted);
	}
	.figure {
		font-size: var(--text-4xl);
		font-weight: 650;
		letter-spacing: -0.02em;
		line-height: 1.1;
	}
	.today {
		font-size: var(--text-sm);
		color: var(--muted);
	}
	.lengths {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
		gap: var(--s-3);
	}
	label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	input {
		height: var(--control-h);
		width: 100%;
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--raised);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
	}
</style>
