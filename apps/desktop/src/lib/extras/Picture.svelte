<script lang="ts">
	// A picture that is read when it comes into view, and let go when the card goes.
	let { load, alt }: { load: () => Promise<Blob>; alt: string } = $props();

	let url = $state<string | null>(null);
	let failed = $state(false);

	function seen(node: HTMLElement) {
		let gone = false;
		const watch = new IntersectionObserver((entries) => {
			if (!entries.some((e) => e.isIntersecting)) return;
			watch.disconnect();
			load().then(
				(blob) => {
					if (!gone) url = URL.createObjectURL(blob);
				},
				() => (failed = true)
			);
		});
		watch.observe(node);
		return {
			destroy() {
				gone = true;
				watch.disconnect();
				if (url) URL.revokeObjectURL(url);
			}
		};
	}
</script>

<div class="frame" use:seen>
	{#if url}<img src={url} {alt} />{:else if failed}<span>The picture could not be read.</span>{/if}
</div>

<style>
	.frame {
		aspect-ratio: 16 / 9;
		display: grid;
		place-items: center;
		overflow: hidden;
		border-radius: var(--r-control);
		background: var(--raised);
		color: var(--muted);
		font-size: var(--text-sm);
	}
	img {
		width: 100%;
		height: 100%;
		object-fit: contain;
	}
</style>
