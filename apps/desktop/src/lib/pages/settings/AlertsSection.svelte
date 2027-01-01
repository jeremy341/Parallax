<script lang="ts">
	import { onMount } from 'svelte';
	import { Toggle, toast } from '$lib/ui';
	import { alertsGet, alertsSet } from '$lib/ipc';
	import type { AlertPrefs } from '$lib/extras/types';
	import SettingsSection from './SettingsSection.svelte';

	let prefs = $state<AlertPrefs | null>(null);
	onMount(async () => {
		try {
			prefs = await alertsGet();
		} catch {
			// The switch stays away: its value is not known.
		}
	});

	async function save(change: Partial<AlertPrefs>) {
		if (!prefs) return;
		const before = prefs;
		prefs = { ...before, ...change };
		try {
			prefs = await alertsSet(prefs);
		} catch (reason) {
			prefs = before;
			toast.error('Could not change the alert', reason instanceof Error ? reason.message : 'The app could not change this.');
		}
	}
</script>

<SettingsSection
	id="alerts"
	title="Alerts"
	about={[
		'A Windows notification from this app. It comes while the app runs, also with the window closed, and Do not disturb holds it back.'
	]}
>
	{#if prefs}
		<div class="set-rows">
			<div class="set-row">
				<Toggle label="Tracker not counting" description="A notice when the tracker has stopped or is turned off while you use the computer. Not for a timed pause." checked={prefs.stopped} onchange={(stopped) => void save({ stopped })} />
			</div>
		</div>
	{:else}
		<p class="set-hint">Waiting for the app to report its settings.</p>
	{/if}
</SettingsSection>
