<script lang="ts">
	// The programs in front, hour by hour, for one day. Kept by the tracker on this computer alone, so it is asked for
	// separately from the report, and nothing here is added to counted time.
	import SeriesList from '$lib/calm/SeriesList.svelte';
	import type { SeriesRow } from '$lib/calm/types';
	import { fromIso } from '$lib/data/analytics';
	import { longDate, projectName } from '$lib/data/format';
	import { daemonPrograms, type ProgramDay } from '$lib/ipc';
	import { daemon } from '$lib/stores/daemon.svelte';
	import { IconButton } from '$lib/ui';

	const KEPT_DAYS = 90;
	const MOST = 5;

	const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
	const shift = (date: string, days: number) => {
		const d = fromIso(date);
		d.setDate(d.getDate() + days);
		return iso(d);
	};

	/** How many days back from today. */
	let back = $state(0);
	let tick = $state(0);
	let day = $state.raw<ProgramDay | null>(null);
	let failed = $state(false);

	// Null while the tracker can't be reached, or is one that keeps no programs.
	const setting = $derived(daemon.status?.reachable ? daemon.status.programs : null);

	$effect(() => {
		const timer = setInterval(() => (tick += 1), 60_000);
		return () => clearInterval(timer);
	});

	$effect(() => {
		void tick;
		if (setting == null) return;
		let stale = false;
		daemonPrograms(shift(iso(new Date()), -back)).then(
			(got) => {
				if (!stale) [day, failed] = [got, false];
			},
			() => {
				if (!stale) failed = true;
			}
		);
		return () => (stale = true);
	});

	function hours(rows: ProgramDay['rows']) {
		const by = new Map<number, Map<string, { seconds: number; projects: Set<string> }>>();
		for (const row of rows) {
			const programs = by.get(row.hour) ?? new Map();
			by.set(row.hour, programs);
			const program = programs.get(row.program) ?? { seconds: 0, projects: new Set<string>() };
			programs.set(row.program, program);
			program.seconds += row.seconds;
			if (row.project) program.projects.add(projectName(row.project));
		}
		return [...by]
			.sort(([a], [b]) => a - b)
			.map(([hour, programs]) => {
				const all: SeriesRow[] = [...programs]
					.map(([name, p]) => ({ key: name, label: name, value: p.seconds, note: p.projects.size ? [...p.projects].join(', ') : undefined }))
					.sort((a, b) => b.value - a.value);
				const rest = all.slice(MOST);
				const shown = all.slice(0, MOST);
				if (rest.length) shown.push({ key: '\0rest', label: `${rest.length} more`, value: rest.reduce((sum, r) => sum + r.value, 0) });
				return { hour, label: `${String(hour).padStart(2, '0')}:00`, rows: shown };
			});
	}
</script>

{#if setting != null && day && (day.on || day.any)}
	<section class="box" aria-labelledby="programs-h">
		<div class="card-head">
			<h2 id="programs-h">Programs in front</h2>
			<div class="stepper">
				<IconButton icon="chevron-left" size="sm" label="Earlier day" disabled={back >= KEPT_DAYS - 1} onclick={() => (back += 1)} />
				<span class="when">{back === 0 ? 'Today' : longDate(day.date)}</span>
				<IconButton icon="chevron-right" size="sm" label="Later day" disabled={back === 0} onclick={() => (back -= 1)} />
			</div>
		</div>
		<p class="quiet note">This stays on this computer and is never uploaded. It is not counted time.{day.on ? '' : ' Keeping it is off.'}</p>
		{#if failed}
			<p class="quiet" role="status">The tracker did not answer. This may be out of date.</p>
		{/if}
		{#each hours(day.rows) as h (h.hour)}
			<div class="hour">
				<h3 class="mono">{h.label}</h3>
				<SeriesList rows={h.rows} max={3600} />
			</div>
		{:else}
			<p class="quiet">Nothing kept for this day.</p>
		{/each}
	</section>
{/if}

<style>
	.stepper { display: flex; align-items: center; gap: var(--s-2); }
	.when { min-width: 9ch; text-align: center; color: var(--muted); font-size: var(--text-xs); }
	.note { margin: 0 0 var(--s-3); font-size: var(--text-xs); }
	.hour { display: grid; grid-template-columns: 48px minmax(0, 1fr); gap: var(--s-3); padding: var(--s-2) 0; border-top: 1px solid var(--line); }
	h3 { margin: 0; padding-top: 9px; color: var(--muted); font-size: var(--text-xs); font-weight: 400; }
</style>
