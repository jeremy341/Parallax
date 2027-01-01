<script lang="ts">
	// One day in order: what the tracker counted, with notes and snapshots at their times. Notes can be added to today
	// and deleted from any day. Everything here stays on this computer.
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { fromIso, iso, shiftIso } from '$lib/data/analytics';
	import { stretchesOf, timelineOf } from '$lib/data/day';
	import { duration, kindInfo, shortDate } from '$lib/data/format';
	import type { LocalReport } from '$lib/data/local';
	import Picture from '$lib/extras/Picture.svelte';
	import type { Note, Notes, Snapshot } from '$lib/extras/types';
	import { localReport, noteAdd, noteDelete, notesList, snapshotList, snapshotPicture } from '$lib/ipc';
	import { Button, Dialog, EmptyState, ErrorState, IconButton, PageHeader, Select, Skeleton, toast } from '$lib/ui';

	let report = $state.raw<LocalReport | null>(null);
	let notes = $state.raw<Notes>({ notes: [], projects: [] });
	let snapshots = $state.raw<Snapshot[]>([]);
	let error = $state<string | null>(null);
	let busy = $state(false);

	const why = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));

	async function load() {
		busy = true;
		error = null;
		try {
			report = await localReport();
		} catch (reason) {
			error = why(reason);
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void load();
		notesList().then((n) => (notes = n), (reason) => toast.error('The notes could not be read', why(reason)));
		snapshotList().then((s) => (snapshots = s), (reason) => toast.error('The snapshots could not be read', why(reason)));
	});

	const today = iso(new Date());
	const date = $derived.by(() => {
		const asked = page.url.searchParams.get('date');
		return asked && /^\d{4}-\d{2}-\d{2}$/.test(asked) && asked <= today ? asked : today;
	});
	const stretches = $derived(report ? stretchesOf(report, date) : []);
	const items = $derived(timelineOf(stretches, notes.notes, snapshots, date));
	const counted = $derived(stretches.reduce((n, s) => n + s.counted_s, 0));

	const clock = (secs: number) => new Date(secs * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
	const name = $derived(fromIso(date).toLocaleDateString('en-US', { weekday: 'long' }));

	let text = $state('');
	let project = $state('');
	let saving = $state(false);

	async function add(event: SubmitEvent) {
		event.preventDefault();
		if (!text.trim() || saving) return;
		saving = true;
		try {
			notes = await noteAdd(text, project || null);
			text = '';
		} catch (reason) {
			toast.error('The note was not saved', why(reason));
		} finally {
			saving = false;
		}
	}

	let doomed = $state<Note | null>(null);
	let asking = $state(false);

	async function remove() {
		if (!doomed) return;
		try {
			notes = await noteDelete(doomed.id);
			asking = false;
		} catch (reason) {
			toast.error('The note was not deleted', why(reason));
		}
	}
</script>

<svelte:head><title>Day · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Day" description="{name}, {shortDate(date)}, {date.slice(0, 4)}. Notes stay on this computer." local={{ rule: report?.rule, busy, onrefresh: () => void load() }} />

	<nav class="days" aria-label="Days">
		<Button size="sm" icon="chevron-left" href="/day?date={shiftIso(date, -1)}" disabled={!!report && date <= report.since}>Day before</Button>
		<Button size="sm" iconEnd="chevron-right" href="/day?date={shiftIso(date, 1)}" disabled={date >= today}>Day after</Button>
		{#if date !== today}<Button size="sm" href="/day">Today</Button>{/if}
	</nav>

	{#if date === today}
		<form class="box add" onsubmit={add}>
			<label class="sr-only" for="note">New note</label>
			<textarea id="note" rows="2" maxlength="2000" placeholder="What did you do, or plan to do?" bind:value={text}></textarea>
			<div class="row">
				<Select label="Project" hideLabel options={[{ value: '', label: 'No project' }, ...notes.projects.map((p) => ({ value: p, label: p }))]} bind:value={project} />
				<Button type="submit" variant="primary" icon="plus" loading={saving} disabled={!text.trim()}>Add note</Button>
			</div>
		</form>
	{/if}

	{#if error}
		<ErrorState title="The day could not be read" message={error} onretry={() => void load()} />
	{:else if !report}
		<Skeleton height="160px" />
	{:else if items.length === 0}
		<EmptyState icon="calendar" title="Nothing on this day" description="No counted time, notes or snapshots." />
	{:else}
		<section class="box">
			<div class="card-head">
				<h2>In order</h2>
				<span class="quiet">{duration(counted)} counted</span>
			</div>
			<ol>
				{#each items as item (item.key)}
					<li>
						<span class="when mono">{clock(item.at)}</span>
						{#if 'stretch' in item}
							<div class="what">
								<span class="head">{item.stretch.project ?? 'No project'}</span>
								<span class="quiet">{kindInfo(item.stretch.class).label}, until {clock(item.stretch.end)}</span>
							</div>
							<span class="time mono">{duration(item.stretch.counted_s)}</span>
						{:else if 'note' in item}
							<div class="what note">
								<span class="quiet">Note{item.note.project ? `, ${item.note.project}` : ''}</span>
								<span class="text">{item.note.text}</span>
							</div>
							<IconButton icon="trash" size="sm" label="Delete this note" onclick={() => ((doomed = item.note), (asking = true))} />
						{:else}
							<div class="what">
								<span class="quiet">Snapshot{item.snapshot.project ? `, ${item.snapshot.project}` : ''}</span>
								{#if item.snapshot.note}<span class="text">{item.snapshot.note}</span>{/if}
								<a class="shot" href="/snapshots">
									<Picture load={() => snapshotPicture(item.snapshot.id)} alt="Snapshot at {clock(item.at)}" />
								</a>
							</div>
						{/if}
					</li>
				{/each}
			</ol>
		</section>
	{/if}
</div>

<Dialog bind:open={asking} title="Delete this note?" description={doomed?.text} tone="danger">
	{#snippet actions()}
		<Button variant="secondary" onclick={() => (asking = false)}>Cancel</Button>
		<Button variant="primary" icon="trash" onclick={() => void remove()}>Delete</Button>
	{/snippet}
</Dialog>

<style>
	.days,
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--s-2);
	}
	.days {
		justify-content: flex-start;
	}
	.add {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
	}
	textarea {
		width: 100%;
		resize: vertical;
		padding: var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--well);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
	}
	ol {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	li {
		display: grid;
		grid-template-columns: 72px minmax(0, 1fr) auto;
		align-items: start;
		gap: var(--s-3);
		padding: var(--s-3) 0;
		border-top: 1px solid var(--line);
	}
	li:first-child {
		border-top: 0;
	}
	.when,
	.time {
		font-size: var(--text-xs);
		line-height: 20px;
		white-space: nowrap;
	}
	.when {
		color: var(--muted);
	}
	.what {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		overflow-wrap: anywhere;
		font-size: var(--text-md);
	}
	.head {
		font-weight: 500;
	}
	.note {
		padding-left: var(--s-3);
		border-left: 2px solid var(--accent);
	}
	.text {
		white-space: pre-wrap;
	}
	.shot {
		display: block;
		width: min(260px, 100%);
		margin-top: var(--s-2);
	}
</style>
