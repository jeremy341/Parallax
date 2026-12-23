<script lang="ts">
	// Today's one dark panel: the counted total first, what it is made of beside it, then four facts in one row.
	import type { Breakdown } from '$lib/data/activity';
	import { USUAL_WEEKS } from '$lib/data/analytics';
	import { duration, exactDuration, KIND_GROUPS, kindInfo, percentText, type KindInfo } from '$lib/data/format';
	import { InfoButton } from '$lib/ui';

	interface Props {
		/** Today's counted total. */
		counted: number;
		/** Today's agent runtime: shown on its own, never added. */
		agent: number;
		breakdown: Breakdown;
		/** Counted time that fell while an agent ran; undefined when agent times are not reported. */
		together: number | undefined;
		streak: number;
		/** Counted time over the last 7 days, today included. */
		week: number;
		weekday: string;
		usual: { weeks: number; average_s: number };
	}
	let { counted, agent, breakdown, together, streak, week, weekday, usual }: Props = $props();

	/** The parts of counted time. "Other" (a kind from a newer server) appears only when there is some. */
	const PARTS: KindInfo['group'][] = ['observed', 'estimated', 'joined', 'other'];
	const split = $derived(breakdown.rows.length > 0 && !breakdown.overlaps);
	const parts = $derived(
		PARTS.map((group) => ({
			group,
			label: KIND_GROUPS[group],
			seconds: breakdown.rows.filter((r) => kindInfo(r.id).group === group).reduce((sum, r) => sum + r.seconds, 0)
		})).filter((p) => p.group !== 'other' || p.seconds > 0)
	);
	const categories = $derived([...breakdown.rows].sort((a, b) => b.seconds - a.seconds));
	const share = (seconds: number) => percentText(breakdown.seconds > 0 ? (seconds / breakdown.seconds) * 100 : 0);

	const hasUsual = $derived(usual.weeks > 0 && usual.average_s > 0);
	const diff = $derived(Math.floor(counted / 60) - Math.floor(usual.average_s / 60));
</script>

<section class="panel" aria-labelledby="counted-h">
	<div class="top">
		<div class="total">
			<div class="label">
				<h2 id="counted-h">Counted today</h2>
				<InfoButton label="About today's counted time">
					<!-- Kept short enough to open inside the window; it scrolls, by wheel or keyboard. -->
					<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
					<div class="about" role="region" aria-label="Details of today's counted time" tabindex="0">
					<p>Counted while an agent ran: <b class="num">{together === undefined ? 'not reported' : duration(together)}</b>{together === undefined ? '' : ', already in the total'}.</p>
					{#if split}
						<p><b>By category</b></p>
						<ul class="categories">
							{#each categories as c (c.id)}
								<li>
									<span>{c.label}</span>
									<span class="num" title={exactDuration(c.seconds)}>{duration(c.seconds)} · {share(c.seconds)}</span>
									<small>{c.note}</small>
								</li>
							{/each}
						</ul>
						<p>Shares are of today's timed categories. Gaps and unobserved time are not in them.</p>
					{/if}
					<p><b>What we can't tell</b></p>
					<ul>
						<li>Short pauses, such as thinking away from the keyboard, and quiet reading are only estimated. They are labelled as estimates.</li>
						<li>Time away from the tracked tools is not seen. Parallax only sees the apps it tracks.</li>
						<li>A device that is not tracked is not seen. Its work does not appear here.</li>
						<li>Agent runtime is not your attention. It is shown on its own and is never added to counted time.</li>
						<li>Missing data is shown as missing, not as zero.</li>
					</ul>
					<p>Counted work time includes manual editor activity, observed input, and separately labelled estimates for short work pauses or quiet reading. Agent runtime and unsupported gaps are not added.</p>
					<p>A usual {weekday} is the average counted time of up to {USUAL_WEEKS} earlier {weekday}s, days with nothing counted as zero.{usual.weeks ? ` ${usual.weeks} are used here.` : ''}</p>
					</div>
				</InfoButton>
			</div>
			<p class="figure num">{duration(counted)}</p>
		</div>

		<div class="made">
			{#if split}
				<div class="bar" aria-hidden="true">
					{#each parts.filter((p) => p.seconds > 0) as p (p.group)}
						<i class={p.group} style:flex-grow={p.seconds}></i>
					{/each}
				</div>
				<ul class="key" aria-label="Today's counted time in parts">
					{#each parts as p (p.group)}
						<li><i class={p.group} aria-hidden="true"></i>{p.label} <b class="num">{duration(p.seconds)}</b></li>
					{/each}
				</ul>
				{#if Math.abs(counted - breakdown.seconds) > 1}
					<p class="msg">
						{counted > breakdown.seconds ? `The split covers ${duration(breakdown.seconds)} of the counted total.` : 'The timed split and the daily total do not match in this report.'}
					</p>
				{/if}
			{:else if breakdown.overlaps}
				<p class="msg"><b>No reliable split.</b> This report puts some seconds in two categories.</p>
			{:else if counted > 0}
				<p class="msg"><b>Total only.</b> The timed categories are not reported.</p>
			{:else}
				<p class="msg">Your first counted minutes will show up here.</p>
			{/if}
		</div>
	</div>

	<dl>
		<div>
			<dt>Usual {weekday}</dt>
			{#if hasUsual}
				<dd class="v num">{duration(usual.average_s)}</dd>
				<dd class="n">{diff === 0 ? 'About the same today' : `${duration(Math.abs(diff) * 60)} ${diff > 0 ? 'past it' : 'short of it'}`}</dd>
			{:else}
				<dd class="missing">Not enough history</dd>
			{/if}
		</div>
		<div>
			<dt><i class="hatch" aria-hidden="true"></i>Agent runtime</dt>
			<dd class="v num">{duration(agent)}</dd>
			<dd class="n">Not added</dd>
		</div>
		<div>
			<dt>Last 7 days</dt>
			<dd class="v num">{duration(week)}</dd>
			<dd class="n">Counted, with today</dd>
		</div>
		<div>
			<dt>Days in a row</dt>
			<dd class="v num">{streak}</dd>
			<dd class="n">With counted time</dd>
		</div>
	</dl>
</section>

<style>
	/* The panel is dark in both themes, so it takes only the --field tokens for its own text and marks. */
	.panel {
		container-type: inline-size;
		display: grid;
		gap: var(--s-6);
		min-width: 0;
		padding: var(--s-6);
		border-radius: var(--r-card);
		background: var(--field);
		color: var(--field-ink);
	}
	.top {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: end;
		gap: var(--s-4) var(--s-7);
	}
	.label {
		display: flex;
		align-items: center;
		gap: var(--s-1);
		color: var(--field-muted);
	}
	h2 {
		font-size: var(--text-md);
		font-weight: 500;
		letter-spacing: normal;
	}
	/* The info button is drawn for light surfaces; here it needs the panel's colours. */
	.label :global(.info > button) {
		color: var(--field-muted);
	}
	.label :global(.info > button:hover),
	.label :global(.info > button[aria-expanded='true']) {
		background: var(--field-line);
		color: var(--field-ink);
	}
	.figure {
		margin-top: var(--s-2);
		font-size: clamp(3.5rem, 9cqw, 4.75rem);
		font-weight: 500;
		line-height: 1;
		letter-spacing: -0.05em;
		white-space: nowrap;
	}
	.made {
		min-width: 0;
		padding-bottom: 6px;
	}
	.bar {
		display: flex;
		gap: 2px;
		height: 10px;
	}
	.bar i {
		flex-basis: 0;
		min-width: 2px;
		border-radius: 3px;
	}
	.observed {
		background: var(--accent);
	}
	.estimated {
		background: #f8cba9;
	}
	.joined {
		background: var(--field-muted);
	}
	.other {
		background: #6f6e75;
	}
	.key {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-1) var(--s-4);
		margin: var(--s-3) 0 0;
		padding: 0;
		list-style: none;
		color: var(--field-muted);
		font-size: var(--text-sm);
	}
	.key li {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.key i {
		width: 10px;
		height: 10px;
		border-radius: 3px;
	}
	.key b {
		color: var(--field-ink);
		font-weight: 500;
	}
	.msg {
		margin-top: var(--s-2);
		color: var(--field-muted);
		font-size: var(--text-sm);
	}
	.msg b {
		color: var(--field-ink);
		font-weight: 500;
	}
	/* Always one row: the app's smallest window still leaves each fact about 130 px. */
	dl {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--s-4);
		margin: 0;
	}
	dl > div {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}
	dt,
	.n,
	.missing {
		color: var(--field-muted);
		font-size: var(--text-sm);
	}
	dt {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.n {
		font-size: var(--text-xs);
	}
	dd {
		margin: 0;
	}
	.v {
		font-size: 1.5rem;
		font-weight: 500;
		line-height: 1.3;
		letter-spacing: -0.03em;
	}
	.hatch {
		width: 10px;
		height: 10px;
		flex: none;
		border-radius: 3px;
		background: repeating-linear-gradient(135deg, var(--field-ink) 0 1.5px, transparent 1.5px 4px) var(--field-line);
	}
	/* Inside the popover, which is on the page's own colours. The button sits near the top of the page, about
	   270 px down at most, so this height keeps the whole popover in the window. */
	.about {
		max-height: min(26rem, calc(100vh - 310px));
		overflow: auto;
	}
	.about > * + * {
		margin-top: var(--s-2);
	}
	.categories {
		margin: var(--s-2) 0 0;
		list-style: none;
	}
	.panel .categories {
		padding-left: 0;
	}
	.categories li {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0 var(--s-3);
	}
	.categories li + li {
		margin-top: var(--s-2);
	}
	.categories small {
		flex-basis: 100%;
		color: var(--muted);
		font-size: var(--text-xs);
	}
	@container (max-width: 560px) {
		.top {
			grid-template-columns: minmax(0, 1fr);
		}
	}
	@media (forced-colors: active) {
		.panel {
			border: 1px solid CanvasText;
		}
		.bar i,
		.key i,
		.hatch {
			border: 1px solid CanvasText;
		}
	}
</style>
