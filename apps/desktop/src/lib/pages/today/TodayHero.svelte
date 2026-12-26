<script lang="ts">
	// Today's orange field, the website's hero made useful: the page title over whatever today's numbers are, with the
	// logo standing to the right in dithered pixels (lib/ui/dither.ts). Also the shape of the page while it loads.
	import type { Snippet } from 'svelte';
	import { longDate } from '$lib/data/format';
	import { Icon } from '$lib/ui';
	import { dither } from '$lib/ui/dither';

	interface Props {
		/** YYYY-MM-DD, once known. */
		date?: string;
		/** The numbers are sample data: say so under the title. */
		sample: boolean;
		children: Snippet;
	}
	let { date, sample, children }: Props = $props();
</script>

<section class="hero" data-dither-host aria-labelledby="today-h">
	<div class="fx" aria-hidden="true"><canvas {@attach dither({ edge: 44, intro: true })}></canvas></div>
	<!-- Holds the logo's place; the canvas draws it. -->
	<div class="mark" data-dither-mark aria-hidden="true"></div>
	<div class="in">
		<header>
			<h1 id="today-h">Today</h1>
			<p class="date">{date ? longDate(date) : '\u00a0'}</p>
			{#if sample}<p class="sample"><Icon name="info" size={14} />Sample data — not connected to your account yet</p>{/if}
		</header>
		{@render children()}
	</div>
</section>

<style>
	/* One flat field of the logo's orange in both themes, edge to edge across the content column and up under the
	   title bar. White (--hero-paper) is for the large type only; small type is ink. */
	.hero {
		--edge: 44px;
		position: relative;
		overflow: clip;
		margin: calc(-1 * var(--page-top, 0px)) calc((100% - 100cqw) / 2 - var(--page-pad)) 0;
		background: var(--hero);
		color: var(--hero-ink);
	}
	.hero :global(:focus-visible) {
		outline-color: var(--hero-ink);
	}
	.hero :global(::selection) {
		background: var(--hero-ink);
		color: var(--hero-paper);
	}
	.fx {
		position: absolute;
		inset: 0;
		overflow: hidden;
		pointer-events: none;
	}
	canvas {
		position: absolute;
		top: 0;
		left: 0;
		image-rendering: pixelated;
	}
	/* 56 by 36 logo units, lined up with the column's right edge and clear of the window buttons. The whole mark stays
	   inside the field. */
	.mark {
		position: absolute;
		top: calc(var(--page-top, var(--s-5)) + var(--s-1));
		right: max(var(--page-pad), (100% - var(--page-w)) / 2);
		/* Never so wide that it reaches the lines under the title. */
		width: clamp(224px, min(47%, 100% - 408px), 452px);
		aspect-ratio: 56 / 36;
		pointer-events: none;
	}
	.in {
		container-type: inline-size;
		position: relative;
		width: min(100% - 2 * var(--page-pad), var(--page-w));
		margin-inline: auto;
		padding: var(--page-top, var(--s-5)) 0 calc(var(--edge) + var(--s-2));
	}
	h1 {
		font-size: var(--text-title);
		font-weight: 800;
		line-height: 1;
		letter-spacing: -0.045em;
		color: var(--hero-paper);
	}
	.date {
		margin-top: var(--s-2);
		font-size: var(--text-md);
		font-weight: 600;
	}
	.sample {
		display: flex;
		align-items: center;
		gap: 6px;
		font-size: var(--text-sm);
	}
	@media (forced-colors: active) {
		.hero {
			border-bottom: 1px solid CanvasText;
		}
		.fx {
			display: none;
		}
	}
</style>
