<script lang="ts">
	import type { ProjectSettings } from '$lib/data/extra';
	import { InfoButton } from '$lib/ui';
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
			<InfoButton label="About Archive" text={['Archived projects move to the Archived group on the Projects page.']} />
		</div>
		<ArchiveButton {settings} {onchange} />
	</section>
	<section class="row" aria-labelledby="{uid}-repo">
		<div class="what">
			<h3 id="{uid}-repo">Repository</h3>
			<InfoButton label="About Repository" text={['Link the project’s Git repository. It appears only in your dashboard.']} />
		</div>
		<RepositoryField {settings} {onchange} />
	</section>
</div>

<style>
	.settings {
		display: grid;
	}
	/* The control drops under its name when the window leaves no room beside it. */
	.row {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--s-2) var(--s-4);
		align-items: flex-start;
		padding: var(--s-3) 0;
		border-top: 1px solid var(--line);
	}
	.row:last-child {
		padding-bottom: 0;
	}
	.what {
		display: flex;
		align-items: center;
		gap: var(--s-1);
		min-height: var(--control-h-sm);
	}
	/* The control sits at the right, also after it has wrapped. */
	.row > :global(:last-child) {
		margin-left: auto;
	}
	h3 {
		margin: 0;
		font-size: 14px;
		font-weight: 500;
		color: var(--ink);
	}
</style>
