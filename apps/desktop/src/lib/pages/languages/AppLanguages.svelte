<script lang="ts">
	// Which language went with which app: a bar per app, split by language, with the figures written under it.
	import BarList from '$lib/charts/BarList.svelte';
	import ChartFrame from '$lib/charts/ChartFrame.svelte';
	import Legend from '$lib/charts/Legend.svelte';
	import { Picking } from '$lib/charts/picking.svelte';
	import { OTHER_COLOUR } from '$lib/data/analytics';
	import { appLanguages } from '$lib/data/breakdown';
	import { duration, unreported } from '$lib/data/format';
	import { colourOf } from '$lib/data/parts';
	import type { Entry } from '$lib/data/types';

	let { entries, rangeLabel }: { entries: Entry[]; rangeLabel: string } = $props();

	const data = $derived(appLanguages(entries, 5, 6));
	const named = (id: string) => (id === ' rest' ? 'Other' : unreported(id));
	const columns = $derived(data.columns.map((c) => ({ ...c, label: named(c.id), colour: c.id === ' rest' ? OTHER_COLOUR : colourOf('language', c.id, c.id) })));
	const rows = $derived(
		data.rows.map((r, y) => {
			const parts = columns.map((c, x) => ({ id: c.id, label: c.label, seconds: data.cells[y][x], colour: c.colour }));
			return { key: r.id, label: named(r.id), figure: duration(r.seconds), bars: [parts], written: parts };
		})
	);
	const table = $derived({
		caption: `Counted time by app or editor and language, ${rangeLabel}`,
		columns: ['App or editor', ...columns.map((c) => c.label), 'All'],
		rows: data.rows.map((r, y) => [named(r.id), ...data.cells[y].map((s) => (s > 0 ? duration(s) : '–')), duration(r.seconds)])
	});

	/** A language picked in the legend, followed through every bar. */
	const pick = new Picking();
	const chosen = $derived(columns.some((c) => c.id === pick.id) ? pick.id : null);
</script>

<ChartFrame title="Which language, in which app" heading={2} meta={[rangeLabel]} notes={['A bar is the counted time in one app, split by language. All bars share one scale.']} {table}>
	<BarList {rows} label="Counted time by app and language" picked={chosen} />
	<Legend label="Languages" {pick} items={columns.map((c) => ({ id: c.id, label: c.label, colour: c.colour }))} />
</ChartFrame>
