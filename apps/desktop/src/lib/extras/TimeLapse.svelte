<script lang="ts">
	// Make, find and delete the time-lapse of one kept recording. It follows the edits: what is cut is left out and
	// what is covered stays covered, and an edit deletes a video made before it.
	import { Button, Select, toast } from '$lib/ui';
	import { stopwatch } from '$lib/recording/words';
	import { timelapseDelete, timelapseGet, timelapseMake, timelapseOpenFolder } from '$lib/ipc';
	import type { Timelapse } from './types';

	/** `coveredMs` is the captured time a reviewer would get; `edits` changes when the recording was edited. */
	let { id, coveredMs, edits }: { id: string; coveredMs: number; edits: unknown } = $props();

	const SPEEDS = [15, 30, 60, 120];
	let speed = $state('30');
	let made = $state.raw<Timelapse | null>(null);
	let making = $state(false);

	$effect(() => {
		void edits;
		const wanted = id;
		timelapseGet(wanted).then(
			(t) => wanted === id && (made = t),
			() => {}
		);
	});

	const seconds = $derived(coveredMs / 1000 / Number(speed));
	const size = (bytes: number) => (bytes < 1_000_000 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`);
	const why = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));

	async function make() {
		making = true;
		try {
			made = await timelapseMake(id, Number(speed));
		} catch (reason) {
			toast.error('The time-lapse was not made', why(reason));
		} finally {
			making = false;
		}
	}

	async function remove() {
		try {
			await timelapseDelete(id);
			made = null;
		} catch (reason) {
			toast.error('The time-lapse was not deleted', why(reason));
		}
	}
</script>

<section class="lapse" aria-label="Time-lapse">
	<div>
		<h3>Time-lapse</h3>
		<p>An MP4 with your cuts left out and covered areas painted over. It stays on this computer. Unlike the recording it is not encrypted.</p>
	</div>
	<div class="row">
		<Select label="Speed" options={SPEEDS.map((s) => ({ value: String(s), label: `${s} times` }))} bind:value={speed} disabled={making} />
		<Button size="sm" loading={making} disabled={seconds < 1} onclick={() => void make()}>{made ? 'Make again' : 'Make time-lapse'}</Button>
		<span class="length">{seconds < 1 ? 'Too short at this speed.' : `About ${stopwatch(seconds * 1000)} long.`}</span>
	</div>
	{#if made}
		<div class="row" role="status">
			<span class="length">Made at {made.speed} times: {stopwatch(made.seconds * 1000)}, {size(made.bytes)}.</span>
			<Button size="sm" icon="external" onclick={() => void timelapseOpenFolder().catch((e) => toast.error('Could not open the folder', why(e)))}>Open folder</Button>
			<Button size="sm" icon="trash" onclick={() => void remove()}>Delete video</Button>
		</div>
	{/if}
</section>

<style>
	.lapse {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
		padding-top: var(--s-4);
		border-top: 1px solid var(--line);
	}
	h3 {
		margin: 0;
		font-size: var(--text-md);
		font-weight: 600;
	}
	p,
	.length {
		margin: 2px 0 0;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--s-3);
	}
	.row .length {
		margin: 0;
		line-height: 32px;
	}
</style>
