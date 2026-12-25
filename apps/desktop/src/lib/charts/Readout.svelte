<script lang="ts">
	// The line under a chart that says what is being read. It keeps its height, and its words fade out instead of
	// vanishing.
	interface Props {
		/** A stronger first part. */
		lead?: string;
		text?: string;
		/** Takes back the space below it while empty (`.pxc-readout.idle`). */
		idle?: boolean;
		/** Announce changes. Leave off when the chart has its own live region. */
		live?: boolean;
	}
	let { lead = '', text = '', idle = false, live = false }: Props = $props();

	let kept = { lead: '', text: '' };
	const shown = $derived(lead !== '' || text !== '');
	const last = $derived.by(() => (lead || text ? (kept = { lead, text }) : kept));
</script>

<p class={['pxc-readout', idle && 'idle', !shown && 'off']} aria-live={live ? 'polite' : undefined} aria-hidden={shown ? undefined : 'true'}>
	{#if last.lead}<b>{last.lead}</b>{/if}
	{last.text}
</p>
