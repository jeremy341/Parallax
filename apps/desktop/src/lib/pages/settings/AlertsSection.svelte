<script lang="ts">
	import { onMount } from 'svelte';
	import { Select, Toggle, toast } from '$lib/ui';
	import { alertsGet, alertsSet } from '$lib/ipc';
	import type { AlertPrefs } from '$lib/extras/types';
	import SettingsSection from './SettingsSection.svelte';

	let prefs = $state<AlertPrefs | null>(null);
	onMount(async () => {
		try {
			prefs = await alertsGet();
		} catch {
			// The switches stay away: their values are not known.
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

	/** An emptied or odd field keeps the old value. */
	function number(input: HTMLInputElement, was: number): number {
		const value = Math.round(input.valueAsNumber);
		if (Number.isFinite(value) && value > 0) return value;
		input.value = String(was);
		return was;
	}

	const HOURS = Array.from({ length: 24 }, (_, h) => ({ value: String(h), label: `${String(h).padStart(2, '0')}:00` }));
</script>

<SettingsSection
	id="alerts"
	title="Alerts"
	about={[
		'Windows notifications from this app. They come while it runs, also with the window closed, and Do not disturb holds them back.',
		'They only read counted time. Nothing here changes it.'
	]}
>
	{#if prefs}
		<div class="set-rows">
			<div class="set-row">
				<Toggle label="Daily target" description="A notice when today's counted time on this computer reaches it." checked={prefs.target} onchange={(target) => void save({ target })} />
				{#if prefs.target}
					<label class="amount">
						Target in minutes
						<input type="number" min="1" max="1440" step="15" value={prefs.target_min} onchange={(e) => void save({ target_min: number(e.currentTarget, prefs!.target_min) })} />
					</label>
				{/if}
			</div>
			<div class="set-row">
				<Toggle label="Break reminder" description="A notice after a long stretch of work without a 5 minute break." checked={prefs.breaks} onchange={(breaks) => void save({ breaks })} />
				{#if prefs.breaks}
					<label class="amount">
						After minutes of work
						<input type="number" min="10" max="480" step="5" value={prefs.break_after_min} onchange={(e) => void save({ break_after_min: number(e.currentTarget, prefs!.break_after_min) })} />
					</label>
				{/if}
			</div>
			<div class="set-row">
				<Toggle label="Summary of the day" description="The day's counted time, once, at the hour you choose." checked={prefs.summary} onchange={(summary) => void save({ summary })} />
				{#if prefs.summary}
					<div class="amount">
						<Select label="At" options={HOURS} value={String(prefs.summary_hour)} onchange={(hour) => void save({ summary_hour: Number(hour) })} />
					</div>
				{/if}
			</div>
			<div class="set-row">
				<Toggle label="Tracker not counting" description="A notice when the tracker has stopped or is turned off while you use the computer. Not for a timed pause." checked={prefs.stopped} onchange={(stopped) => void save({ stopped })} />
			</div>
		</div>
	{:else}
		<p class="set-hint">Waiting for the app to report its settings.</p>
	{/if}
</SettingsSection>

<style>
	.amount {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: var(--s-3);
		margin-left: auto;
		font-size: var(--text-sm);
		color: var(--muted);
	}
	input {
		width: 96px;
		height: 32px;
		padding: 0 var(--s-3);
		border: 0;
		border-radius: var(--r-control);
		background: var(--well);
		color: var(--ink);
		font: inherit;
		font-size: var(--text-md);
	}
</style>
