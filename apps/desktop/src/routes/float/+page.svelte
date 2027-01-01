<script lang="ts">
	// The small floating window: today, the daily target and the focus timer. Drag it by its words.
	import { onMount } from 'svelte';
	import { IconButton, formatDuration, splitDuration } from '$lib/ui';
	import { daemon } from '$lib/stores/daemon.svelte';
	import { alertsGet, floatSet } from '$lib/ipc';
	import TimerButtons from '$lib/extras/TimerButtons.svelte';
	import { TimerView, clockText, phaseName } from '$lib/extras/timer.svelte';

	const view = new TimerView();
	let targetMin = $state<number | null>(null);

	async function readTarget() {
		try {
			const alerts = await alertsGet();
			targetMin = alerts.target ? alerts.target_min : null;
		} catch {
			targetMin = null;
		}
	}

	onMount(() => {
		const stop = view.connect();
		void readTarget();
		const again = setInterval(() => void readTarget(), 30_000);
		return () => {
			clearInterval(again);
			stop();
		};
	});

	const s = $derived(daemon.status);
	const today = $derived(splitDuration(s?.today_secs));
	const share = $derived(targetMin && s ? Math.min(100, (s.today_secs / (targetMin * 60)) * 100) : 0);
</script>

<svelte:head><title>Parallax timer</title></svelte:head>

<main data-tauri-drag-region>
	<header data-tauri-drag-region>
		<h1 data-tauri-drag-region>Today</h1>
		<IconButton icon="x" label="Close the floating window" size="sm" onclick={() => void floatSet(false)} />
	</header>

	<div class="today" data-tauri-drag-region>
		{#if s?.reachable}
			<p class="big num" data-tauri-drag-region>{today.h}<span>h</span> {today.m}<span>m</span></p>
		{:else}
			<p class="miss" data-tauri-drag-region>Tracker not running</p>
		{/if}
		{#if targetMin}
			<p class="small" data-tauri-drag-region>Target {formatDuration(targetMin * 60)}</p>
		{/if}
	</div>
	{#if targetMin}
		<div class="bar" role="progressbar" aria-label="Daily target" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(share)}>
			<i style:width="{share}%"></i>
		</div>
	{/if}

	<section aria-label="Focus timer">
		<p class="small" data-tauri-drag-region>
			{#if view.state?.mode}
				{phaseName(view.state)}{view.state.paused ? ', paused' : ''} <strong class="num">{clockText(view.shown)}</strong>
			{:else}
				Focus timer
			{/if}
		</p>
		<TimerButtons {view} mode="pomodoro" small />
	</section>
</main>

<style>
	main {
		height: 100dvh;
		display: flex;
		flex-direction: column;
		gap: var(--s-2);
		padding: var(--s-2) var(--s-3) var(--s-3);
		overflow: hidden;
		background: var(--surface);
		color: var(--ink);
		border: 1px solid var(--line);
	}
	header,
	.today {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--s-2);
	}
	.today {
		align-items: baseline;
	}
	h1,
	.small {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 400;
		color: var(--muted);
	}
	.big {
		margin: 0;
		font-size: var(--text-3xl);
		font-weight: 600;
		line-height: 1.1;
		letter-spacing: -0.03em;
	}
	.big span {
		font-size: 0.55em;
		color: var(--muted);
		margin-left: 1px;
	}
	.miss {
		margin: 0;
		font-size: var(--text-md);
		color: var(--muted);
	}
	.bar {
		flex: none;
		height: 4px;
		border-radius: 999px;
		background: var(--well);
	}
	.bar i {
		display: block;
		height: 100%;
		border-radius: 999px;
		background: var(--accent);
	}
	section {
		display: flex;
		flex-direction: column;
		gap: var(--s-2);
		margin-top: auto;
	}
	strong {
		font-size: var(--text-md);
		color: var(--ink);
		margin-left: var(--s-2);
	}
</style>
