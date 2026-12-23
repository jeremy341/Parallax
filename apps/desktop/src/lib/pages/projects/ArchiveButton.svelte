<script lang="ts">
	import { Button, toast } from '$lib/ui';
	import { extraSource, manageSource, SAMPLE_NOTICE, type ProjectSettings } from '$lib/data/extra';
	import { messageOf } from '$lib/pages/loader.svelte';

	interface Props {
		settings: ProjectSettings;
		onchange: (next: ProjectSettings) => void;
	}
	let { settings, onchange }: Props = $props();

	let busy = $state(false);
	let error = $state('');
	let notice = $state('');

	async function toggle() {
		if (busy) return;
		busy = true;
		error = '';
		const archive = !settings.archived;
		try {
			const next = await manageSource.setArchived(settings.name, archive);
			onchange(next);
			const title = archive ? `Archived “${settings.name}”` : `Unarchived “${settings.name}”`;
			notice = title;
			if (extraSource.kind === 'sample') toast.show({ tone: 'info', title, message: SAMPLE_NOTICE });
			else toast.ok(title);
		} catch (reason) {
			error = messageOf(reason);
		} finally {
			busy = false;
		}
	}
</script>

<div class="archive">
	<p class="state">{settings.archived ? 'Archived' : 'Active'}</p>
	<div class="acts">
		<Button size="sm" loading={busy} onclick={() => void toggle()}>{settings.archived ? 'Unarchive project' : 'Archive project'}</Button>
		{#if error}<Button size="sm" variant="ghost" onclick={() => void toggle()}>Try again</Button>{/if}
	</div>
	{#if error}<p class="err" role="alert">{error}</p>{/if}
	<span class="sr-only" aria-live="polite">{notice}</span>
</div>

<style>
	.archive {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--s-2) var(--s-3);
		text-align: right;
	}
	.state {
		margin: 0;
		font-size: 13px;
		color: var(--muted);
	}
	.acts {
		display: flex;
		flex-wrap: wrap;
		gap: var(--s-2);
		justify-content: flex-end;
	}
	.err {
		margin: 0;
		max-width: 46ch;
		font-size: 13px;
		color: var(--off);
	}
</style>
