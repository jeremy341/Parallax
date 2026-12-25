<script lang="ts">
	import { tick } from 'svelte';
	import { Button, toast } from '$lib/ui';
	import { openExternal } from '$lib/ipc';
	import { checkRepositoryUrl, extraSource, manageSource, SAMPLE_NOTICE, type ProjectSettings } from '$lib/data/extra';
	import { messageOf } from '$lib/pages/loader.svelte';

	interface Props {
		settings: ProjectSettings;
		onchange: (next: ProjectSettings) => void;
	}
	let { settings, onchange }: Props = $props();

	const uid = $props.id();
	let region: HTMLElement | undefined = $state();
	let input: HTMLInputElement | undefined = $state();

	let editing = $state(false);
	let draft = $state('');
	let saving = $state(false);
	/** null: nothing to retry. Otherwise the value the last save tried to store (null = remove the link). */
	let attempt = $state<{ url: string | null } | null>(null);
	let error = $state('');
	let notice = $state('');

	const hasLink = $derived(settings.repo_url !== null);

	async function startEdit() {
		draft = settings.repo_url ?? '';
		error = '';
		attempt = null;
		editing = true;
		await tick();
		input?.focus();
		input?.select();
	}

	async function leaveEdit() {
		editing = false;
		error = '';
		attempt = null;
		await tick();
		region?.focus();
	}

	function onkey(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			if (!saving) void leaveEdit();
		}
	}

	function submit(e: SubmitEvent) {
		e.preventDefault();
		const checked = checkRepositoryUrl(draft);
		if (!checked.ok) {
			error = checked.message;
			attempt = null;
			input?.focus();
			return;
		}
		void save(checked.value);
	}

	async function save(url: string | null) {
		if (saving) return;
		saving = true;
		error = '';
		attempt = { url };
		try {
			const next = await manageSource.setRepository(settings.name, url);
			onchange(next);
			attempt = null;
			const title = url ? 'Repository link saved' : 'Repository link removed';
			notice = title;
			if (extraSource.kind === 'sample') toast.show({ tone: 'info', title, message: SAMPLE_NOTICE });
			else toast.ok(title);
			if (editing) await leaveEdit();
			else {
				await tick();
				region?.focus();
			}
		} catch (reason) {
			error = messageOf(reason);
		} finally {
			saving = false;
		}
	}

	async function open(url: string) {
		try {
			await openExternal(url);
		} catch (reason) {
			toast.error('Could not open the link', reason instanceof Error ? reason.message : undefined);
		}
	}
</script>

<div class="repo" bind:this={region} tabindex="-1">
	{#if editing}
		<form class="edit" onsubmit={submit} novalidate>
			<label class="lbl" for="{uid}-url">Repository URL</label>
			<input
				id="{uid}-url"
				bind:this={input}
				bind:value={draft}
				type="text"
				inputmode="url"
				autocomplete="off"
				spellcheck="false"
				placeholder="https://git.example.com/team/project"
				disabled={saving}
				aria-invalid={error ? 'true' : undefined}
				aria-describedby="{uid}-hint{error ? ` ${uid}-error` : ''}"
				onkeydown={onkey}
			/>
			<p id="{uid}-hint" class="hint">HTTPS only, with no username, password, query or # fragment. Parallax does not contact the repository.</p>
			<div class="acts">
				<Button type="submit" variant="primary" size="sm" loading={saving}>{saving ? 'Saving…' : 'Save link'}</Button>
				<Button size="sm" variant="ghost" disabled={saving} onclick={() => void leaveEdit()}>Cancel</Button>
			</div>
		</form>
	{:else}
		<div class="view">
			{#if hasLink && settings.repo_url}
				<button type="button" class="url" onclick={() => void open(settings.repo_url ?? '')}>{settings.repo_url}</button>
				{#if settings.repo_suggested}<span class="sug">Suggested from your activity</span>{/if}
			{:else}
				<span class="none">No repository linked</span>
			{/if}
			<div class="acts">
				<Button size="sm" disabled={saving} onclick={() => void startEdit()}>{hasLink ? 'Edit link' : 'Set link'}</Button>
				{#if hasLink}
					<Button size="sm" variant="ghost" loading={saving} onclick={() => void save(null)}>Remove link</Button>
				{/if}
			</div>
		</div>
	{/if}

	{#if error}
		<div class="err" id="{uid}-error" role="alert">
			<p>{error}</p>
			{#if attempt}<Button size="sm" onclick={() => attempt && void save(attempt.url)}>Try again</Button>{/if}
		</div>
	{/if}
	<span class="sr-only" aria-live="polite">{notice}</span>
</div>

<style>
	.repo {
		display: grid;
		gap: var(--s-2);
		min-width: 0;
		max-width: 46ch;
		justify-items: end;
		text-align: right;
	}
	.repo:focus {
		outline: none;
	}
	.repo:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
		border-radius: var(--r-bar);
	}
	.view,
	.edit {
		display: grid;
		gap: var(--s-2);
		justify-items: end;
		min-width: 0;
		width: 100%;
	}
	/* The link and its buttons share a line while they fit. */
	.view {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--s-2) var(--s-3);
	}
	.url {
		max-width: 100%;
		padding: 0;
		border: 0;
		background: none;
		color: var(--ink);
		font-family: var(--mono);
		font-size: 13px;
		text-align: right;
		text-decoration: underline;
		text-decoration-color: var(--line-strong);
		text-underline-offset: 3px;
		overflow-wrap: anywhere;
		cursor: pointer;
	}
	.url:hover {
		text-decoration-color: var(--ink);
	}
	.url:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
		border-radius: var(--r-bar);
	}
	.none,
	.sug {
		font-size: 13px;
		color: var(--muted);
	}
	.lbl {
		font-size: 12px;
		color: var(--muted);
		text-align: left;
		justify-self: stretch;
	}
	.edit input {
		width: 100%;
		height: 36px;
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--well);
		color: var(--ink);
		font-family: var(--mono);
		font-size: 13px;
	}
	.edit input:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.edit input[aria-invalid='true'] {
		outline: 2px solid var(--off);
		outline-offset: -2px;
	}
	.hint {
		margin: 0;
		font-size: 12px;
		color: var(--muted);
		text-align: left;
		justify-self: stretch;
	}
	.acts {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-2);
		justify-content: flex-end;
	}
	.err {
		display: grid;
		gap: var(--s-2);
		justify-items: end;
		max-width: 46ch;
	}
	.err p {
		margin: 0;
		font-size: 13px;
		color: var(--off);
	}
</style>
