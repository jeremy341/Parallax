<script lang="ts">
	// The prompts by app, as one bar and its key. The key says the numbers, so no app is told apart by colour alone.
	import SplitBar from '$lib/calm/SplitBar.svelte';
	import { percentText } from '$lib/data/format';

	interface Props {
		apps: { id: string; label: string; prompts: number; colour: string }[];
	}
	let { apps }: Props = $props();

	let picked = $state<string | null>(null);
	const total = $derived(apps.reduce((n, a) => n + a.prompts, 0));
</script>

<div onpointerleave={() => (picked = null)} role="presentation">
	<SplitBar parts={apps.map((a) => ({ id: a.id, label: a.label, seconds: a.prompts, colour: a.colour }))} {picked} />
	<ul aria-label="Prompts by app">
		{#each apps as a (a.id)}
			<li>
				<button type="button" onpointerenter={() => (picked = a.id)} onfocus={() => (picked = a.id)} onblur={() => (picked = null)} onclick={() => (picked = a.id)}>
					<b class="num">{a.prompts.toLocaleString('en-US')}</b>
					<span class="name"><i class="swatch" style:background={a.colour} aria-hidden="true"></i>{a.label}</span>
					<span class="share num">{percentText((a.prompts / total) * 100)}</span>
				</button>
			</li>
		{/each}
	</ul>
</div>

<style>
	ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(104px, 1fr)); gap: var(--s-3) var(--s-2); margin: var(--s-3) 0 0; padding: 0; list-style: none; }
	button { display: block; width: 100%; margin: -2px -4px; padding: 2px 4px; border: 0; border-radius: var(--r-block); background: none; text-align: left; transition: background-color var(--m-out) var(--ease); }
	@media (hover: hover) {
		button:hover { background: var(--hover); }
	}
	b { display: block; font-size: var(--text-card); line-height: 20px; font-weight: 600; }
	.name { display: flex; align-items: center; gap: 6px; overflow-wrap: anywhere; color: var(--muted); font-size: 11px; line-height: 15px; }
	.share { display: block; padding-left: 14px; color: var(--muted); font: 11px/15px var(--mono); }
</style>
