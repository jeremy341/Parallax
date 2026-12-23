<script lang="ts">
	import type { Breakdown } from '$lib/data/activity';
	import { USUAL_WEEKS } from '$lib/data/analytics';
	import Donut from '$lib/charts/Donut.svelte';
	import { duration, exactDuration, KIND_GROUPS, kindInfo, percentText, type KindInfo } from '$lib/data/format';
	import { Icon, InfoButton } from '$lib/ui';

	interface Props {
		/** Today's counted total. */
		counted: number;
		/** Today's agent runtime: shown on its own, never added. */
		agent: number;
		breakdown: Breakdown;
		/** Counted time that fell while an agent ran; undefined when agent times are not reported. */
		together: number | undefined;
		streak: number;
		weekday: string;
		usual: { weeks: number; average_s: number };
	}
	let { counted, agent, breakdown, together, streak, weekday, usual }: Props = $props();

	let active = $state<string | null>(null);
	const diff = $derived(Math.floor(counted / 60) - Math.floor(usual.average_s / 60));

	/** The three parts of counted time. "Other" (a kind from a newer server) appears only when there is some. */
	const PARTS: { group: KindInfo['group']; colour: string }[] = [
		{ group: 'observed', colour: 'var(--cat-1)' },
		{ group: 'estimated', colour: 'var(--cat-2)' },
		{ group: 'joined', colour: 'var(--cat-3)' },
		{ group: 'other', colour: 'var(--cat-other)' }
	];
	const colourOf = (group: KindInfo['group']) => PARTS.find((p) => p.group === group)!.colour;

	const split = $derived(breakdown.rows.length > 0 && !breakdown.overlaps);
	const parts = $derived(
		PARTS.map((p) => ({
			...p,
			label: KIND_GROUPS[p.group],
			seconds: breakdown.rows.filter((r) => kindInfo(r.id).group === p.group).reduce((sum, r) => sum + r.seconds, 0)
		})).filter((p) => p.group !== 'other' || p.seconds > 0)
	);
	const categories = $derived([...breakdown.rows].sort((a, b) => b.seconds - a.seconds));
	const share = (seconds: number) => percentText(breakdown.seconds > 0 ? (seconds / breakdown.seconds) * 100 : 0);
</script>

<section class="box card" aria-labelledby="time-h">
	<header>
		<h2 id="time-h">Counted today</h2>
		<InfoButton label="What we can't tell">
			<p><b>What we can't tell</b></p>
			<ul>
				<li>Short pauses, such as thinking away from the keyboard, and quiet reading are only estimated. They are labelled as estimates.</li>
				<li>Time away from the tracked tools is not seen. Parallax only sees the apps it tracks.</li>
				<li>A device that is not tracked is not seen. Its work does not appear here.</li>
				<li>Agent runtime is not your attention. It is shown on its own and is never added to counted time.</li>
				<li>Missing data is shown as missing, not as zero.</li>
			</ul>
			<p>Counted work time includes manual editor activity, observed input, and separately labelled estimates for short work pauses or quiet reading. Agent runtime and unsupported gaps are not added.</p>
			<p>The split shows shares of today's counted time. Gaps and unobserved time are not in it.</p>
			<p>A usual {weekday} is the average counted time of up to {USUAL_WEEKS} earlier {weekday}s, days with nothing counted as zero.{usual.weeks ? ` ${usual.weeks} are used here.` : ''}</p>
		</InfoButton>
	</header>

	<div class="hero">
		<Donut parts={split ? parts.map((p) => ({ id: p.group, value: p.seconds, colour: p.colour })) : []} bind:active size={232} thickness={22}>
			<p class="total num">{duration(counted)}</p>
			<span class="sub">counted</span>
		</Donut>

		<div class="split">
			{#if split}
				<ul class="rows" aria-label="Today's counted time in parts">
					{#each parts as p (p.group)}
						<li onpointerenter={() => (active = p.group)} onpointerleave={() => (active = null)}>
							<span class="key" style:background={p.colour} aria-hidden="true"></span>
							<span class="name">{p.label}</span>
							<b class="num">{duration(p.seconds)}</b>
							<span class="pct num">{share(p.seconds)}</span>
						</li>
					{/each}
				</ul>
				{#if Math.abs(counted - breakdown.seconds) > 1}
					<p class="msg">
						{counted > breakdown.seconds ? `The split covers ${duration(breakdown.seconds)} of the counted total.` : 'The timed split and the daily total do not match in this report.'}
					</p>
				{/if}
				<details>
					<summary>All categories<Icon name="chevron-down" size={14} /></summary>
					<ul class="rows" aria-label="Today's counted time by category">
						{#each categories as c (c.id)}
							<li>
								<span class="key" style:background={colourOf(kindInfo(c.id).group)} aria-hidden="true"></span>
								<span class="name">{c.label}<small>{c.note}</small></span>
								<b class="num" title={exactDuration(c.seconds)}>{duration(c.seconds)}</b>
								<span class="pct num">{share(c.seconds)}</span>
							</li>
						{/each}
					</ul>
				</details>
			{:else if breakdown.overlaps}
				<p class="msg"><b>No reliable split.</b> This report puts some seconds in two categories, so the split is not drawn.</p>
			{:else if counted > 0}
				<p class="msg"><b>Total only.</b> The daily total is available, but the timed categories are not reported.</p>
			{:else}
				<p class="msg"><b>No counted activity yet today.</b> Your first counted minutes will show up here.</p>
			{/if}
		</div>

		<dl>
			<div>
				<dt><span class="key hatched" aria-hidden="true"></span>Agent runtime</dt>
				<dd class="v num">{duration(agent)}</dd>
				<dd>Not added to counted time</dd>
			</div>
			<div>
				<dt>With an agent running</dt>
				{#if together === undefined}<dd>Not reported</dd>{:else}<dd class="v num">{duration(together)}</dd><dd>Already in the counted total</dd>{/if}
			</div>
			<div>
				<dt>Days in a row</dt>
				<dd class="v num">{streak}</dd>
				<dd>Days with counted time</dd>
			</div>
			<div>
				<dt>A usual {weekday}</dt>
				{#if usual.weeks === 0 || usual.average_s === 0}
					<dd>Not enough history</dd>
				{:else}
					<dd class="v num">{duration(usual.average_s)}</dd>
					<dd>{diff === 0 ? 'About the same today' : `Today is ${duration(Math.abs(diff) * 60)} ${diff > 0 ? 'ahead' : 'behind'}`}</dd>
				{/if}
			</div>
		</dl>
	</div>
</section>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--s-4);
		container-type: inline-size;
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--s-3);
	}
	h2 {
		font-size: var(--text-card);
		letter-spacing: -0.02em;
	}
	.hero {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) minmax(12rem, 15rem);
		align-items: center;
		gap: var(--s-6);
	}
	.total {
		font-size: var(--text-3xl, 2.5rem);
		font-weight: 600;
		line-height: 1.1;
		letter-spacing: -0.04em;
		white-space: nowrap;
	}
	.sub {
		color: var(--muted);
		font-size: var(--text-sm);
	}
	.rows {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.rows li {
		display: flex;
		align-items: baseline;
		gap: var(--s-2);
		padding: 5px 0;
	}
	.key {
		align-self: center;
		width: 10px;
		height: 10px;
		flex: none;
		border-radius: 3px;
	}
	.name {
		flex: 1;
		min-width: 0;
	}
	.rows li:has(small) .key {
		align-self: flex-start;
		margin-top: 6px;
	}
	.rows small {
		display: block;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	b {
		font-weight: 500;
	}
	.pct {
		width: 4ch;
		flex: none;
		color: var(--muted);
		text-align: right;
	}
	summary {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		margin-top: var(--s-2);
		border-radius: 6px;
		color: var(--muted);
		font-size: var(--text-sm);
		cursor: pointer;
		list-style: none;
	}
	summary::-webkit-details-marker {
		display: none;
	}
	summary:hover {
		color: var(--ink);
	}
	details[open] summary :global(svg) {
		rotate: 180deg;
	}
	details[open] summary {
		margin-bottom: var(--s-2);
	}
	.msg {
		color: var(--muted);
		font-size: var(--text-sm);
	}
	.msg b {
		color: var(--ink);
	}
	dl {
		display: grid;
		gap: var(--s-3);
		margin: 0;
		padding-left: var(--s-5);
		border-left: 1px solid var(--line);
	}
	dt {
		display: flex;
		align-items: center;
		gap: 6px;
		color: var(--muted);
		font-size: var(--text-sm);
	}
	dd {
		margin: 0;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	dd.v {
		color: var(--ink);
		font-size: var(--text-xl);
		font-weight: 500;
		letter-spacing: -0.02em;
	}
	/* The side figures go under the ring and list first, then the list goes under the ring. */
	@container (max-width: 760px) {
		.hero {
			grid-template-columns: auto minmax(0, 1fr);
		}
		dl {
			grid-column: 1 / -1;
			grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
			padding: var(--s-4) 0 0;
			border-left: 0;
			border-top: 1px solid var(--line);
		}
	}
	@container (max-width: 520px) {
		.hero {
			grid-template-columns: minmax(0, 1fr);
			justify-items: center;
		}
		.split,
		dl {
			justify-self: stretch;
		}
	}
	@media (forced-colors: active) {
		.key {
			border: 1px solid CanvasText;
		}
	}
</style>
