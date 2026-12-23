<script lang="ts">
	import type { Breakdown } from '$lib/data/activity';
	import { duration, exactDuration, KIND_GROUPS, kindInfo, percentText, type KindInfo } from '$lib/data/format';
	import { Icon, InfoButton } from '$lib/ui';

	interface Props {
		/** Today's counted total. */
		counted: number;
		/** Today's agent runtime: shown on its own, never added. */
		agent: number;
		breakdown: Breakdown;
	}
	let { counted, agent, breakdown }: Props = $props();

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
		</InfoButton>
	</header>

	<p class="total num">{duration(counted)}</p>

	{#if split}
		<div class="bar" aria-hidden="true">
			{#each parts.filter((p) => p.seconds > 0) as p (p.group)}
				<i style:flex-grow={p.seconds} style:background={p.colour}></i>
			{/each}
		</div>
		<ul class="rows" aria-label="Today's counted time in parts">
			{#each parts as p (p.group)}
				<li>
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

	<p class="agent">
		<span class="key hatched" aria-hidden="true"></span>
		<span class="name">Agent runtime <small>Not added to counted time</small></span>
		<b class="num">{duration(agent)}</b>
	</p>
</section>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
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
	.total {
		font-size: var(--text-4xl);
		font-weight: 500;
		line-height: 1;
		letter-spacing: -0.04em;
	}
	.bar {
		display: flex;
		gap: 2px;
		height: 14px;
		overflow: hidden;
		border-radius: var(--r-bar);
	}
	.bar i {
		flex-basis: 0;
		min-width: 2px;
	}
	.rows {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.rows li,
	.agent {
		display: flex;
		align-items: baseline;
		gap: var(--s-2);
		padding: 4px 0;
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
	/* Kept at the foot of the card, apart from the split: agent runtime is not a part of it. */
	.agent {
		margin-top: auto;
		padding-top: var(--s-4);
	}
	.agent small {
		margin-left: var(--s-2);
		color: var(--muted);
		font-size: var(--text-xs);
	}
	@media (forced-colors: active) {
		.bar i,
		.key {
			border: 1px solid CanvasText;
		}
	}
</style>
