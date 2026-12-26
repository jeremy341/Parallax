<script lang="ts">
	// What stands on Today's orange field: the counted total in the biggest type in the app, what it is made of, and
	// four facts.
	import type { Breakdown } from '$lib/data/activity';
	import { USUAL_WEEKS } from '$lib/data/analytics';
	import { duration, exactDuration, KIND_GROUPS, kindInfo, longDate, percentText, type KindInfo } from '$lib/data/format';
	import { InfoButton } from '$lib/ui';
	import TodayHero from './TodayHero.svelte';

	interface Props {
		/** YYYY-MM-DD. */
		date: string;
		/** The numbers are sample data: say so under the title. */
		sample: boolean;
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
	let { date, sample, counted, agent, breakdown, together, streak, week, weekday, usual }: Props = $props();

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

<TodayHero {date} {sample}>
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
						<li>Writing prompts, reading replies and short pauses are only estimated. They are labelled as estimates.</li>
						<li>Time away from the tracked tools is not seen. Parallax only sees the apps it tracks.</li>
						<li>A device that is not tracked is not seen. Its work does not appear here.</li>
						<li>Agent runtime is not your attention. It is shown on its own and is never added to counted time.</li>
						<li>Missing data is shown as missing, not as zero.</li>
					</ul>
					<p>Counted work time includes editor, terminal and testing activity, and separately labelled estimates for writing prompts, reading replies and short work pauses. Agent runtime and unsupported gaps are not added.</p>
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
</TodayHero>

<style>
	/* On the orange field (TodayHero): white for the large figure only, small type in ink. */
	.total {
		margin-top: var(--s-5);
	}
	/* Above the figure: its letters reach past its tight line box and would take the info button's clicks. */
	.label {
		position: relative;
		z-index: 1;
		display: flex;
		align-items: center;
		gap: var(--s-1);
		color: var(--hero-ink);
	}
	h2 {
		font-size: var(--text-md);
		font-weight: 700;
		letter-spacing: normal;
	}
	/* The info button is drawn for light surfaces; here it takes the field's ink. */
	.label :global(.info > button) {
		color: var(--hero-ink);
	}
	.label :global(.info > button:hover),
	.label :global(.info > button[aria-expanded='true']) {
		background: rgb(17 17 17 / 0.12);
		color: var(--hero-ink);
	}
	.figure {
		width: max-content;
		margin-top: var(--s-1);
		font-size: clamp(4rem, 14cqw, 8.5rem);
		font-weight: 800;
		line-height: 0.92;
		letter-spacing: -0.058em;
		white-space: nowrap;
		color: var(--hero-paper);
	}
	.made {
		min-width: 0;
		margin-top: var(--s-5);
	}
	.bar {
		display: flex;
		gap: 3px;
		height: 20px;
	}
	.bar i {
		flex-basis: 0;
		min-width: 3px;
	}
	/* Told apart by fill as well as colour: solid ink, solid paper, checkered. */
	.observed {
		background: var(--hero-ink);
	}
	.estimated {
		background: var(--hero-paper);
	}
	.joined {
		background: conic-gradient(var(--hero-ink) 25%, transparent 0 50%, var(--hero-ink) 0 75%, transparent 0) 0 0 / 6px 6px;
	}
	.other {
		background: var(--hero-deep);
	}
	.key {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-1) var(--s-5);
		margin: var(--s-3) 0 0;
		padding: 0;
		list-style: none;
		font-size: var(--text-sm);
		font-weight: 500;
	}
	.key li {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.key i {
		width: 12px;
		height: 12px;
	}
	.key b {
		font-weight: 800;
	}
	.msg {
		margin-top: var(--s-2);
		font-size: var(--text-sm);
		font-weight: 500;
	}
	/* Always one row: the app's smallest window still leaves each fact about 130 px. */
	dl {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--s-4);
		margin: var(--s-5) 0 0;
		padding-top: var(--s-3);
		border-top: 2px solid var(--hero-ink);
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
		font-size: var(--text-sm);
		font-weight: 500;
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
		font-size: clamp(1.5rem, 4cqw, 2rem);
		font-weight: 800;
		line-height: 1.2;
		letter-spacing: -0.04em;
	}
	.hatch {
		width: 12px;
		height: 12px;
		flex: none;
		background: repeating-linear-gradient(135deg, var(--hero-ink) 0 1.5px, transparent 1.5px 4px) var(--hero-paper);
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
	.about .categories {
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
	/* A narrow column has no room beside the figure for the logo. */
	@container (max-width: 520px) {
		dl {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
	@media (forced-colors: active) {
		.bar i,
		.key i,
		.hatch {
			border: 1px solid CanvasText;
		}
	}
</style>
