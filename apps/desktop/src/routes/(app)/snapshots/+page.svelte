<script lang="ts">
	// Devlog snapshots: a picture with the project, branch, newest commit and a note, kept on this computer only.
	import { onMount } from 'svelte';
	import { Button, Card, Dialog, EmptyState, ErrorState, PageHeader, Select, Skeleton, toast } from '$lib/ui';
	import Picture from '$lib/extras/Picture.svelte';
	import type { Snapshot, SnapshotSettings } from '$lib/extras/types';
	import {
		onSnapshotPending,
		recordingSources,
		snapshotDelete,
		snapshotDiscard,
		snapshotKeep,
		snapshotList,
		snapshotOpenFolder,
		snapshotPending,
		snapshotPendingPicture,
		snapshotPicture,
		snapshotSaveCopy,
		snapshotSetSettings,
		snapshotSettings,
		snapshotTake
	} from '$lib/ipc';
	import type { RecordingSource } from '$lib/recording/types';

	let list = $state<Snapshot[] | null>(null);
	let settings = $state<SnapshotSettings | null>(null);
	let problem = $state<string | null>(null);
	let project = $state('');

	let intro = $state(false);
	let picking = $state(false);
	let sources = $state<RecordingSource[] | null>(null);
	let sourceProblem = $state<string | null>(null);
	let taking = $state(false);

	let waiting = $state<Snapshot | null>(null);
	let preview = $state<string | null>(null);
	let previewOpen = $state(false);
	let note = $state('');
	let doomed = $state<Snapshot | null>(null);
	let doomedOpen = $state(false);

	const words = (error: unknown) => (error instanceof Error ? error.message : 'The app could not complete that.');
	const when = (ms: number) => new Date(ms).toLocaleString('en-US', { weekday: 'short', month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
	const named = (s: Snapshot) => s.project ?? 'No project';

	const projects = $derived([...new Set((list ?? []).map(named))].sort());
	const options = $derived([{ value: '', label: 'All projects' }, ...projects.map((p) => ({ value: p, label: p }))]);
	const shown = $derived((list ?? []).filter((s) => !project || named(s) === project));

	async function load() {
		problem = null;
		try {
			[list, settings] = await Promise.all([snapshotList(), snapshotSettings()]);
		} catch (error) {
			problem = words(error);
		}
	}

	async function showPending() {
		try {
			const held = await snapshotPending();
			if (!held) return;
			const blob = await snapshotPendingPicture();
			if (preview) URL.revokeObjectURL(preview);
			preview = URL.createObjectURL(blob);
			waiting = held;
			note = '';
			previewOpen = true;
		} catch (error) {
			toast.error('Could not show the picture', words(error));
		}
	}

	onMount(() => {
		void load();
		void showPending();
		const stop = onSnapshotPending(() => void showPending());
		return () => {
			void stop.then((un) => un());
			if (preview) URL.revokeObjectURL(preview);
		};
	});

	async function choose() {
		sources = null;
		sourceProblem = null;
		picking = true;
		try {
			sources = await recordingSources();
		} catch (error) {
			sourceProblem = words(error);
		}
	}

	function start() {
		if (settings && !settings.intro_seen) intro = true;
		else void choose();
	}

	async function change(next: Partial<Pick<SnapshotSettings, 'shortcut' | 'takes' | 'intro_seen'>>) {
		if (!settings) return;
		const wanted = { ...settings, ...next };
		try {
			settings = await snapshotSetSettings(wanted.shortcut, wanted.takes, wanted.intro_seen);
		} catch (error) {
			toast.error('Could not change that', words(error));
		}
	}

	async function understood() {
		intro = false;
		await change({ intro_seen: true });
		void choose();
	}

	async function take(source: RecordingSource) {
		taking = true;
		picking = false;
		try {
			await snapshotTake(source.id);
			await showPending();
		} catch (error) {
			toast.error('Snapshot not taken', words(error));
		} finally {
			taking = false;
		}
	}

	async function keep() {
		try {
			await snapshotKeep(note);
			previewOpen = false;
			waiting = null;
			await load();
		} catch (error) {
			toast.error('Could not keep it', words(error));
		}
	}

	async function discard() {
		previewOpen = false;
		waiting = null;
		await snapshotDiscard().catch(() => {});
	}

	async function copy(s: Snapshot) {
		try {
			const bitmap = await createImageBitmap(await snapshotPicture(s.id));
			const canvas = document.createElement('canvas');
			[canvas.width, canvas.height] = [bitmap.width, bitmap.height];
			canvas.getContext('2d')!.drawImage(bitmap, 0, 0);
			const png = await new Promise<Blob>((done, failed) => canvas.toBlob((b) => (b ? done(b) : failed(new Error('No picture'))), 'image/png'));
			await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
			toast.ok('Picture copied');
		} catch (error) {
			toast.error('Could not copy the picture', words(error));
		}
	}

	async function save(s: Snapshot) {
		try {
			toast.ok('Saved a copy', await snapshotSaveCopy(s.id));
		} catch (error) {
			toast.error('Could not save a copy', words(error));
		}
	}

	async function remove() {
		const s = doomed;
		doomedOpen = false;
		if (!s) return;
		try {
			await snapshotDelete(s.id);
			await load();
		} catch (error) {
			toast.error('Could not delete it', words(error));
		}
	}
</script>

<svelte:head><title>Snapshots · Parallax</title></svelte:head>

<div class="page">
	<PageHeader title="Snapshots" description="Pictures of your work with a note, for a devlog. They stay on this computer.">
		{#snippet actions()}
			<Button icon="folder" onclick={() => void snapshotOpenFolder().catch((e) => toast.error('Could not open the folder', words(e)))}>Open folder</Button>
			<Button variant="primary" icon="camera" loading={taking} onclick={start}>New snapshot</Button>
		{/snippet}
	</PageHeader>

	{#if problem}
		<ErrorState title="Could not read the snapshots" message={problem} onretry={() => void load()} />
	{:else if !list || !settings}
		<Skeleton height="220px" />
	{:else}
		<Card title="Shortcut" description="Takes a snapshot from any app. The picture is shown before anything is kept.">
			<div class="choices">
				<Select
					label="Shortcut"
					value={settings.shortcut ?? ''}
					options={[{ value: '', label: 'Off' }, ...settings.keys.map((k) => ({ value: k, label: k }))]}
					onchange={(v) => void change({ shortcut: v || null })}
				/>
				<Select
					label="It takes"
					value={settings.takes}
					options={[
						{ value: 'front', label: 'The window in front' },
						{ value: 'screen', label: 'The main screen' }
					]}
					onchange={(v) => void change({ takes: v as SnapshotSettings['takes'] })}
				/>
			</div>
			{#if settings.problem}<p class="warn" role="alert">{settings.problem}</p>{/if}
		</Card>

		{#if !list.length}
			<Card><EmptyState icon="camera" level={2} title="No snapshots yet" description="Take one of a screen or window, add a note, and keep it." /></Card>
		{:else}
			{#if projects.length > 1}
				<div class="filter"><Select label="Project" bind:value={project} {options} /></div>
			{/if}
			<ul class="grid">
				{#each shown as s (s.id)}
					<li class="shot">
						<Picture load={() => snapshotPicture(s.id)} alt={s.note || `Snapshot of ${named(s)}`} />
						<div class="text">
							<p class="head"><strong>{named(s)}</strong> <span>{when(s.at_ms)}</span></p>
							{#if s.commit || s.branch}
								<p class="git mono">{[s.branch, s.commit].filter(Boolean).join(' · ')}{s.subject ? ` ${s.subject}` : ''}</p>
							{/if}
							{#if s.note}<p class="note">{s.note}</p>{/if}
						</div>
						<div class="row">
							<Button size="sm" icon="copy" onclick={() => void copy(s)}>Copy</Button>
							<Button size="sm" icon="download" onclick={() => void save(s)}>Save</Button>
							<Button size="sm" variant="danger" icon="trash" onclick={() => ((doomed = s), (doomedOpen = true))}>Delete</Button>
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
</div>

<Dialog bind:open={intro} title="What a snapshot keeps">
	<div class="say">
		<p>A picture of the screen or window you choose, the project, the git branch, the newest commit's short id and subject, and the note you type.</p>
		<p>They are ordinary files in <span class="mono path">{settings?.folder}</span>. Other programs you run can read them. Parallax never uploads them.</p>
		<p>Apps the recorder never captures, private browser windows and a locked screen are refused. Chrome and Brave do not say that a window is private, so exclude them on the Recording page if that matters.</p>
	</div>
	{#snippet actions()}
		<Button onclick={() => (intro = false)}>Cancel</Button>
		<Button variant="primary" onclick={() => void understood()}>Continue</Button>
	{/snippet}
</Dialog>

<Dialog bind:open={picking} title="What to take">
	{#if sourceProblem}
		<p class="warn" role="alert">{sourceProblem}</p>
	{:else if !sources}
		<Skeleton height="120px" />
	{:else}
		<ul class="sources">
			{#each sources as s (s.id)}
				<li>
					<button type="button" disabled={s.excluded || s.minimized} onclick={() => void take(s)}>
						<strong>{s.name}</strong>
						<span>{s.excluded ? 'Never captured' : s.minimized ? 'Minimized' : s.kind === 'screen' ? 'Whole screen' : (s.app ?? 'Window')}</span>
					</button>
				</li>
			{/each}
		</ul>
	{/if}
	{#snippet actions()}
		<Button onclick={() => (picking = false)}>Cancel</Button>
	{/snippet}
</Dialog>

<Dialog bind:open={previewOpen} title="Keep this picture?" onclose={() => void discard()}>
	{#if waiting && preview}
		<img class="preview" src={preview} alt="What was just taken" />
		<p class="git mono">{[waiting.project ?? 'No project', waiting.branch, waiting.commit].filter(Boolean).join(' · ')}{waiting.subject ? ` ${waiting.subject}` : ''}</p>
		<label class="field">
			<span>Note</span>
			<textarea bind:value={note} rows="3" maxlength="2000" placeholder="What is in it?"></textarea>
		</label>
	{/if}
	{#snippet actions()}
		<Button onclick={() => void discard()}>Discard</Button>
		<Button variant="primary" icon="check" onclick={() => void keep()}>Keep</Button>
	{/snippet}
</Dialog>

<Dialog bind:open={doomedOpen} title="Delete this snapshot?" tone="danger" description="The picture and its note are removed from this computer. Copies you saved elsewhere stay.">
	{#snippet actions()}
		<Button onclick={() => (doomedOpen = false)}>Cancel</Button>
		<Button variant="danger" icon="trash" onclick={() => void remove()}>Delete</Button>
	{/snippet}
</Dialog>

<style>
	.page {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
	}
	.choices {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 260px));
		gap: var(--s-3);
	}
	.filter {
		max-width: 260px;
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
		gap: var(--s-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.shot {
		display: flex;
		flex-direction: column;
		gap: var(--s-3);
		min-width: 0;
		padding: var(--s-3);
		border-radius: var(--r-card);
		background: var(--surface);
	}
	.text {
		display: flex;
		flex-direction: column;
		gap: var(--s-1);
		flex: 1;
	}
	.head {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--s-1) var(--s-3);
	}
	.head strong {
		overflow-wrap: anywhere;
	}
	.head span,
	.git {
		font-size: var(--text-sm);
		color: var(--muted);
		overflow-wrap: anywhere;
	}
	.note {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-2);
	}
	.say {
		display: flex;
		flex-direction: column;
		gap: var(--s-2);
		color: var(--muted);
	}
	.path {
		overflow-wrap: anywhere;
	}
	.warn {
		margin-top: var(--s-2);
		color: var(--off);
		font-size: var(--text-sm);
	}
	.sources {
		display: flex;
		flex-direction: column;
		gap: var(--s-1);
		max-height: 320px;
		overflow-y: auto;
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.sources button {
		width: 100%;
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding: var(--s-2) var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--raised);
		color: var(--ink);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}
	.sources button:disabled {
		opacity: 0.5;
		cursor: default;
	}
	.sources strong {
		font-weight: 500;
		overflow-wrap: anywhere;
	}
	.sources span {
		font-size: var(--text-sm);
		color: var(--muted);
	}
	.preview {
		width: 100%;
		max-height: 260px;
		object-fit: contain;
		border-radius: var(--r-control);
		background: var(--raised);
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	textarea {
		width: 100%;
		padding: var(--s-2) var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--raised);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
		resize: vertical;
	}
</style>
