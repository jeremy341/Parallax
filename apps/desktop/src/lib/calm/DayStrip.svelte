<script lang="ts">
	// Your day, hour by hour: one column for each hour from the first counted one to the last. The line above says what is
	// pointed at, focused or tapped, and the arrow keys move between the columns. Agent runtime is not drawn here.
	import { activityClock } from '$lib/data/activity';
	import { duration } from '$lib/data/format';
	import { hourly } from '$lib/data/split';
	import type { TodayDetail, TodaySpan } from '$lib/data/types';

	let { spans, detail }: { spans: TodaySpan[]; detail?: TodayDetail } = $props();

	const clock = $derived(activityClock(detail));
	const day = $derived(hourly(spans, clock.hours));
	const columns = $derived(
		day.seconds.map((seconds, i) => {
			const from = day.lo + i;
			return {
				seconds,
				tick: clock.label(from).slice(0, 2),
				label: `${clock.label(from)} to ${clock.label(Math.min(from + 1, clock.hours))} · ${duration(seconds)} counted`
			};
		})
	);

	const buttons: HTMLButtonElement[] = $state([]);
	let picked = $state<number | null>(null);
	let stop = $state(0);
	const shown = $derived(picked === null ? undefined : columns[picked]);
	const tabStop = $derived(Math.min(stop, columns.length - 1));

	function key(event: KeyboardEvent, i: number) {
		const next =
			event.key === 'ArrowRight' ? i + 1
			: event.key === 'ArrowLeft' ? i - 1
			: event.key === 'Home' ? 0
			: event.key === 'End' ? columns.length - 1
			: null;
		if (next === null) return;
		event.preventDefault();
		buttons[Math.max(0, Math.min(columns.length - 1, next))]?.focus();
	}
</script>

{#if columns.length === 0}
	<p class="quiet">Nothing counted has a time yet today.</p>
{:else}
	<div class="day">
		<p class="reading">{shown ? shown.label : 'A full column is 60 minutes. Point at or tap an hour.'}</p>
		<div class="hours" role="group" aria-label="Counted time, hour by hour. Arrow keys move between hours." data-many={columns.length > 12 ? '' : undefined} data-picked={shown ? '' : undefined}>
			{#each columns as c, i (day.lo + i)}
				<button
					bind:this={buttons[i]}
					type="button"
					class="col"
					data-on={shown && picked === i ? '' : undefined}
					tabindex={i === tabStop ? 0 : -1}
					aria-label={c.label}
					onpointerenter={() => (picked = i)}
					onpointerleave={(event) => {
						// A tap's pick stays; a mouse's goes when it leaves.
						if (event.pointerType !== 'touch') picked = null;
					}}
					onclick={() => (picked = i)}
					onfocus={() => {
						picked = i;
						stop = i;
					}}
					onblur={() => (picked = null)}
					onkeydown={(event) => key(event, i)}
				>
					<span class="track">
						{#if c.seconds > 0}<i style:height="{Math.min(1, c.seconds / 3600) * 100}%"></i>{/if}
					</span>
					<span class="tick mono" aria-hidden="true">{c.tick}</span>
				</button>
			{/each}
		</div>
	</div>
{/if}

<style>
	.day { min-width: 0; margin-bottom: var(--s-3); container-type: inline-size; }
	.reading { min-height: 19px; margin: 0 0 14px; color: var(--muted); font-variant-numeric: tabular-nums; }
	.hours { display: grid; grid-auto-columns: minmax(0, 1fr); grid-auto-flow: column; column-gap: 4px; }
	.col { display: flex; min-width: 0; flex-direction: column; align-items: center; gap: var(--s-2); padding: 0; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
	.track { display: flex; width: 100%; max-width: 44px; height: 144px; flex-direction: column; justify-content: flex-end; overflow: hidden; border-radius: 4px; background: var(--track); }
	.track i { display: block; min-height: 2px; flex: none; background: var(--accent); transition: opacity var(--m-in) var(--ease); }
	.tick { font-size: 11px; line-height: 14px; white-space: nowrap; }
	.hours[data-picked] .col:not([data-on]) i { opacity: 0.4; }
	.col[data-on] { color: var(--ink); }

	@container (max-width: 520px) {
		.col { gap: 6px; }
		.tick { font-size: 10px; }
		.hours[data-many] .col:nth-child(even) .tick { visibility: hidden; }
	}
	@media (prefers-reduced-motion: no-preference) {
		.track i { transform-origin: bottom; animation: grow 0.5s var(--ease) backwards; }
	}
	@keyframes grow {
		from { transform: scaleY(0); }
	}
	@media (forced-colors: active) {
		.track { border: 1px solid CanvasText; }
		.track i { background: CanvasText; forced-color-adjust: none; }
	}
</style>
