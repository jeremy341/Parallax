<script lang="ts">
	// The day as one strip: a block for each piece of counted work, coloured by what most of it was, and striped blocks
	// where an agent ran while nothing was counted for you. Under it, the same day as a list and a few counts.
	// Point at or focus a block to read it; the arrow keys move between blocks.
	import { activityClock, mergePeriods, overlapPeriods, secondsIn } from '$lib/data/activity';
	import { duration } from '$lib/data/format';
	import { agentAlone, countedStretches, dayBlocks, groupInfo, mainGroup, splitParts, stripDomain, stripTicks, type Block } from '$lib/data/split';
	import type { Period, TodayDetail, TodaySpan } from '$lib/data/types';

	type Item = Period & { block?: Block }; // no block: the agent ran alone

	let { spans, detail, agentTotal }: { spans: TodaySpan[]; detail?: TodayDetail; agentTotal: number } = $props();

	const LIST = 5;
	const clock = $derived(activityClock(detail));

	const view = $derived.by(() => {
		const hours = clock.hours;
		const agent = detail?.agent;
		const blocks: Item[] = dayBlocks(spans, hours).map((block) => ({ start_h: block.start_h, end_h: block.end_h, block }));
		const alone: Item[] = agent ? agentAlone(agent, spans, hours) : [];
		const items = [...blocks, ...alone].sort((a, b) => a.start_h - b.start_h);
		const stretches = countedStretches(spans, hours);
		const list: Item[] = [
			...stretches.map((block) => ({ start_h: block.start_h, end_h: block.end_h, block })),
			// Very short solo runs are drawn but not listed.
			...alone.filter((p) => p.end_h - p.start_h >= 5 / 60)
		].sort((a, b) => b.start_h - a.start_h);
		const together = agent ? secondsIn(overlapPeriods(mergePeriods(spans, 0, hours), mergePeriods(agent, 0, hours))) : undefined;
		return { items, stretches, list, together, domain: stripDomain(items, hours) };
	});

	const lo = $derived(view.domain[0]);
	const width = $derived(view.domain[1] - view.domain[0]);
	const longest = $derived(view.stretches.reduce((most, s) => Math.max(most, s.seconds), 0));

	const buttons: HTMLButtonElement[] = [];
	let picked = $state<number | null>(null);
	let stop = $state(0);
	let all = $state(false);
	const shown = $derived(picked !== null ? view.items[picked] : undefined);
	const tabStop = $derived(Math.min(stop, view.items.length - 1));

	const range = (p: Period) => `${clock.label(p.start_h)} to ${clock.label(p.end_h)}`;
	const groupName = (block: Block) => groupInfo(mainGroup(block.split)).label;
	const colour = (block: Block) => groupInfo(mainGroup(block.split)).colour;
	/** "editing 51m · prompting, reading 7m": what a block of mixed work was made of. */
	function mix(block: Block) {
		const parts = splitParts(block.split).filter((p) => p.seconds >= 30).sort((a, b) => b.seconds - a.seconds);
		return parts.length > 1 ? parts.map((p) => `${p.label.toLowerCase()} ${duration(p.seconds)}`).join(' · ') : '';
	}
	const what = (item: Item) =>
		item.block
			? splitParts(item.block.split).filter((p) => p.seconds >= 60).sort((a, b) => b.seconds - a.seconds).slice(0, 2).map((p) => p.label).join(' · ') || groupName(item.block)
			: 'Agent alone, not counted';

	function key(event: KeyboardEvent, i: number) {
		const next =
			event.key === 'ArrowRight' || event.key === 'ArrowDown' ? i + 1
			: event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? i - 1
			: event.key === 'Home' ? 0
			: event.key === 'End' ? view.items.length - 1
			: null;
		if (next === null) return;
		event.preventDefault();
		buttons[Math.max(0, Math.min(view.items.length - 1, next))]?.focus();
	}
</script>

{#if view.items.length === 0}
	<p class="quiet">Nothing has a time yet today.</p>
{:else}
	<div class="day">
		<div class="strip" role="group" aria-label="Today on one clock. Arrow keys move between blocks." data-picked={picked !== null ? '' : undefined} onpointerleave={() => (picked = null)}>
			{#each view.items as item, i (`${item.block ? 'you' : 'agent'}-${item.start_h}`)}
				<button
					bind:this={buttons[i]}
					type="button"
					class={['block', !item.block && 'swatch-stripe']}
					data-on={picked === i ? '' : undefined}
					data-group={item.block ? mainGroup(item.block.split) : 'agent'}
					tabindex={i === tabStop ? 0 : -1}
					style:left="{((item.start_h - lo) / width) * 100}%"
					style:width="{((item.end_h - item.start_h) / width) * 100}%"
					style:background={item.block ? colour(item.block) : undefined}
					aria-label={item.block ? `${groupName(item.block)}, ${range(item)}, ${duration(item.block.seconds)} counted` : `Agent alone, not counted, ${range(item)}`}
					onpointerenter={() => (picked = i)}
					onfocus={() => {
						picked = i;
						stop = i;
					}}
					onblur={() => (picked = null)}
					onclick={() => (picked = i)}
					onkeydown={(event) => key(event, i)}
				>
					{#if item.block}<span aria-hidden="true">{duration(item.block.seconds)}</span>{/if}
				</button>
			{/each}
		</div>
		<div class="axis mono" aria-hidden="true">
			{#each stripTicks(lo, view.domain[1]) as t (t)}
				<span data-edge={t === lo ? 'start' : t === view.domain[1] ? 'end' : undefined} style:left="{((t - lo) / width) * 100}%">{clock.label(t)}</span>
			{/each}
		</div>
		<p class="reading">
			{#if shown?.block}
				<b>{groupName(shown.block)}</b> · {range(shown)} · {duration(shown.block.seconds)} counted{mix(shown.block) ? ` (${mix(shown.block)})` : ''}
			{:else if shown}
				<b>Agent alone</b> · {range(shown)} · not counted
			{:else if detail?.agent === undefined}
				Agent runtime isn't reported, so only your counted time is drawn.
			{:else}
				Agent ran {duration(agentTotal)}. Time it ran alone is striped and not counted.
			{/if}
		</p>

		<ul class="list" aria-label="Stretches today, newest first">
			{#each all ? view.list : view.list.slice(0, LIST) as item (`${item.block ? 'you' : 'agent'}-${item.start_h}`)}
				<li data-alone={item.block ? undefined : ''}>
					<i class={['swatch', !item.block && 'swatch-stripe']} style:background={item.block ? colour(item.block) : undefined} aria-hidden="true"></i>
					<span class="mono time">{clock.label(item.start_h)}–{clock.label(item.end_h)}</span>
					<span class="what">{what(item)}</span>
					<span class="mono">{duration(item.block ? item.block.seconds : (item.end_h - item.start_h) * 3600)}</span>
				</li>
			{/each}
		</ul>
		{#if view.list.length > LIST}
			<button type="button" class="more" aria-expanded={all} onclick={() => (all = !all)}>{all ? 'Show fewer' : `Show all ${view.list.length}`}</button>
		{/if}

		<dl class="counts">
			<div><dt>Stretches</dt><dd class="num">{view.stretches.length}</dd></div>
			<div><dt>Longest stretch</dt><dd class="num">{duration(longest)}</dd></div>
			<div><dt>Agent running, not added</dt><dd class="num">{detail?.agent === undefined && agentTotal <= 0 ? 'Not reported' : duration(agentTotal)}</dd></div>
			<div><dt>Counted while it ran</dt><dd class="num">{view.together === undefined ? 'Not reported' : duration(view.together)}</dd></div>
		</dl>
	</div>
{/if}

<style>
	.day { display: flex; min-width: 0; flex-direction: column; container-type: inline-size; }
	.strip { position: relative; height: 44px; border-radius: 8px; background: var(--track); }
	.block {
		position: absolute; top: 0; bottom: 0; min-width: 2px; padding: 0; overflow: hidden; border: 0; border-radius: 4px;
		container-type: inline-size; cursor: pointer;
		transition: opacity var(--m-in) var(--ease), transform var(--m-in) var(--ease);
	}
	.block span { display: none; color: var(--accent-ink); font: 11px/1 var(--mono); white-space: nowrap; }
	.block[data-group='term'] span, .block[data-group='other'] span { color: #fff; }
	.block[data-group='gap'] span { color: var(--ink); }
	@container (min-width: 52px) {
		.block span { display: inline; }
	}
	.strip[data-picked] .block { opacity: 0.45; }
	.strip .block:is([data-on], :focus-visible) { opacity: 1; }
	.strip .block:focus-visible { z-index: 1; }
	@media (hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference) {
		.strip .block:hover, .strip .block:focus-visible { transform: scaleY(1.14); }
	}
	.axis { position: relative; height: 14px; margin-top: var(--s-2); color: var(--muted); font-size: 11px; line-height: 14px; }
	.axis span { position: absolute; top: 0; translate: -50% 0; white-space: nowrap; }
	.axis span[data-edge='start'] { translate: none; }
	.axis span[data-edge='end'] { translate: -100% 0; }
	.reading { min-height: 19px; margin-top: 10px; color: var(--muted); }
	.reading b { color: var(--ink); font-weight: 600; }

	.list { margin: var(--s-3) 0 0; padding: 0; list-style: none; }
	.list li { display: grid; grid-template-columns: 8px auto minmax(0, 1fr) auto; align-items: center; gap: var(--s-3); min-height: 36px; border-top: 1px solid var(--line); }
	.list li[data-alone] { color: var(--muted); }
	.time { color: var(--muted); }
	.what { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	.more { align-self: flex-start; padding: 6px 8px; border: 0; border-radius: var(--r-control); background: none; color: var(--muted); font-size: var(--text-xs); font-weight: 600; }
	.more:hover { background: var(--hover); color: var(--ink); }

	.counts { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--s-3); margin: var(--s-3) 0 0; border-top: 1px solid var(--line); padding-top: 14px; }
	.counts > div { display: flex; flex-direction: column-reverse; justify-content: flex-end; }
	.counts dd { margin: 0; font-size: var(--text-xl); line-height: 24px; font-weight: 600; letter-spacing: -0.02em; }
	.counts dt { color: var(--muted); font-size: 11px; line-height: 15px; }
	@container (max-width: 480px) {
		.counts { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.list li { gap: var(--s-2); }
	}

	@media (prefers-reduced-motion: no-preference) {
		.block { animation: grow 0.7s var(--ease) backwards; }
		.block:nth-child(2) { animation-delay: 12ms; }
		.block:nth-child(3) { animation-delay: 24ms; }
		.block:nth-child(4) { animation-delay: 36ms; }
		.block:nth-child(5) { animation-delay: 48ms; }
		.block:nth-child(n + 6) { animation-delay: 60ms; }
	}
	@keyframes grow {
		from { clip-path: inset(0 100% 0 0); }
		to { clip-path: inset(0 0 0 0); }
	}
	@media (forced-colors: active) {
		.block, .list .swatch { border: 1px solid CanvasText; }
	}
</style>
