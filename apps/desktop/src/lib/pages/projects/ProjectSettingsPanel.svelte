<script lang="ts">
	import type { ProjectSettings } from '$lib/data/extra';
	import ArchiveButton from './ArchiveButton.svelte';
	import RepositoryField from './RepositoryField.svelte';

	interface Props {
		settings: ProjectSettings;
		onchange: (next: ProjectSettings) => void;
	}
	let { settings, onchange }: Props = $props();

	const uid = $props.id();
</script>

<div class="settings">
	<section class="row" aria-labelledby="{uid}-archive">
		<div class="what">
			<h3 id="{uid}-archive">Archive</h3>
			<p>Archived projects move to the Archived group on the Projects page.</p>
		</div>
		<ArchiveButton {settings} {onchange} />
	</section>
	<section class="row" aria-labelledby="{uid}-repo">
		<div class="what">
			<h3 id="{uid}-repo">Repository</h3>
			<p>Link the project’s Git repository. It appears only in your dashboard.</p>
		</div>
		<RepositoryField {settings} {onchange} />
	</section>
</div>

<style>
	.settings {
		display: grid;
	}
	/* The control drops under its description when the window leaves no room beside it. */
	.row {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--s-4);
		align-items: flex-start;
		padding: var(--s-4) 0;
		border-top: 1px solid var(--line);
	}
	.what {
		flex: 1 1 18rem;
		display: grid;
		gap: 2px;
		min-width: 0;
	}
	h3 {
		margin: 0;
		font-size: 14px;
		font-weight: 500;
		color: var(--ink);
	}
	.what p {
		margin: 0;
		font-size: 13px;
		color: var(--muted);
		max-width: 52ch;
	}
</style>
