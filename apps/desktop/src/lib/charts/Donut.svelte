<script lang="ts">
	// Parts of one total: a ring with the total in the middle and a key that carries the numbers. Pointing at or
	// focusing a slice or its key shows that part in the middle. The ring is decoration to a screen reader: the key is it.
	import type { Part } from '$lib/calm/types';
	import { duration, percentText } from '$lib/data/format';
	import { intro } from './motion';

	interface Props {
		parts: readonly Part[];
		label: string;
		/** How a part's `seconds` is written. It is a count where the ring is not of time. */
		format?: (value: number) => string;
		/** Said under the total. */
		noun?: string;
	}
	let { parts, label, format = duration, noun = 'counted' }: Props = $props();
	const uid = $props.id();

	const OUTER = 94;
	const INNER = 70;
	const LIFT = 5; // how far the picked slice grows
	const GAP = 2.5 / ((OUTER + INNER) / 2); // radians

	let picked = $state<string | null>(null);
	const shown = $derived(parts.filter((p) => p.seconds > 0));
	const total = $derived(shown.reduce((n, p) => n + p.seconds, 0));
	const one = $derived(shown.find((p) => p.id === picked));
	const share = (seconds: number) => percentText((seconds / total) * 100);

	/** A slice of the ring from angle `a` to `b`, clockwise from the top, with its corners rounded. */
	function slice(a: number, b: number, outer: number): string {
		const c = Math.min(5, (outer - INNER) / 2, (INNER * (b - a)) / 2.2);
		const at = (r: number, angle: number) => `${(100 + r * Math.sin(angle)).toFixed(2)} ${(100 - r * Math.cos(angle)).toFixed(2)}`;
		const arc = (r: number, from: number, to: number) => `A${r} ${r} 0 ${Math.abs(to - from) > Math.PI ? 1 : 0} ${to > from ? 1 : 0} ${at(r, to)}`;
		const o = c / outer;
		const i = c / INNER;
		return (
			`M${at(outer, a + o)}${arc(outer, a + o, b - o)}Q${at(outer, b)} ${at(outer - c, b)}` +
			`L${at(INNER + c, b)}Q${at(INNER, b)} ${at(INNER, b - i)}${arc(INNER, b - i, a + i)}` +
			`Q${at(INNER, a)} ${at(INNER + c, a)}L${at(outer - c, a)}Q${at(outer, a)} ${at(outer, a + o)}Z`
		);
	}

	const slices = $derived.by(() => {
		let from = 0;
		return shown.map((p) => {
			const sweep = (p.seconds / total) * Math.PI * 2;
			const a = from + GAP / 2;
			from += sweep;
			// Never thinner than a sliver that can be seen and pointed at.
			const b = a + Math.max(sweep - GAP, 0.03);
			return { ...p, d: slice(a, b, p.id === picked ? OUTER + LIFT : OUTER) };
		});
	});
</script>

<div class="donut" onpointerleave={() => (picked = null)} role="presentation">
	<div class="ring" {@attach intro}>
		<svg viewBox="0 0 200 200" aria-hidden="true">
			<mask id="{uid}-sweep">
				<circle class="sweep" cx="100" cy="100" r="82" fill="none" stroke="#fff" stroke-width="44" pathLength="1" transform="rotate(-90 100 100)" />
			</mask>
			<g mask="url(#{uid}-sweep)">
				{#if shown.length === 1}
					<circle cx="100" cy="100" r={(OUTER + INNER) / 2} fill="none" stroke={shown[0].colour} stroke-width={OUTER - INNER} />
				{:else}
					{#each slices as s (s.id)}
						<path d={s.d} style:fill={s.colour} data-dim={picked && picked !== s.id ? '' : undefined} onpointerenter={() => (picked = s.id)} role="presentation" />
					{/each}
				{/if}
			</g>
		</svg>
		<p aria-hidden="true">
			<b class="num">{format(one?.seconds ?? total)}</b>
			<span>{one ? `${one.label} · ${share(one.seconds)}` : noun}</span>
		</p>
	</div>
	<ul aria-label={label}>
		{#each shown as p (p.id)}
			<li>
				<button type="button" data-on={picked === p.id ? '' : undefined} onpointerenter={() => (picked = p.id)} onfocus={() => (picked = p.id)} onblur={() => (picked = null)} onclick={() => (picked = p.id)}>
					<i class="swatch" style:background={p.colour} aria-hidden="true"></i>
					<span class="name">{p.label}</span>
					<span class="num">{format(p.seconds)}</span>
					<span class="num share">{share(p.seconds)}</span>
				</button>
			</li>
		{/each}
	</ul>
</div>

<style>
	.donut { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: var(--s-4) var(--s-5); }
	.ring { position: relative; width: 196px; flex: none; }
	svg { display: block; width: 100%; overflow: visible; }
	path { transition: d var(--m-in) var(--ease), opacity var(--m-in) var(--ease); }
	path[data-dim] { opacity: 0.35; }
	.ring p { position: absolute; inset: 24%; display: flex; flex-direction: column; align-items: center; justify-content: center; margin: 0; text-align: center; pointer-events: none; }
	.ring b { font-size: var(--text-2xl); line-height: 26px; font-weight: 600; letter-spacing: -0.02em; white-space: nowrap; }
	.ring p span { max-width: 100%; overflow: hidden; color: var(--muted); font-size: 11px; line-height: 15px; text-overflow: ellipsis; white-space: nowrap; }
	ul { display: grid; flex: 1 1 210px; min-width: 0; margin: 0; padding: 0; list-style: none; }
	li { border-top: 1px solid var(--line); }
	li:first-child { border-top: 0; }
	button { display: grid; grid-template-columns: 8px minmax(0, 1fr) auto 36px; align-items: center; gap: var(--s-2); width: 100%; min-height: 32px; padding: 2px var(--s-2); border: 0; border-radius: var(--r-block); background: none; text-align: left; transition: background-color var(--m-out) var(--ease); }
	button[data-on] { background: var(--hover); }
	.name { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
	.num { font-size: var(--text-xs); white-space: nowrap; }
	.share { color: var(--muted); text-align: right; }
	@media (prefers-reduced-motion: no-preference) {
		:global([data-intro]) .sweep { stroke-dasharray: 1; animation: sweep 0.7s var(--ease) both; }
	}
	@keyframes sweep { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
	@media (forced-colors: active) {
		path { stroke: CanvasText; }
	}
</style>
