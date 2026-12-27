<script lang="ts">
  import { Select, Toggle } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { recorder } from '$lib/stores/recorder.svelte';
  import type { RecorderSettings } from './types';
  import { LENGTHS, SHORTCUTS } from './words';

  /** How long the buffer is, what the save button and the shortcut save, and whether sessions are kept by themselves. */
  const settings = $derived(recorder.status?.settings);
  const inMinutes = (n: number) => ({ value: String(n), label: n === 1 ? '1 minute' : `${n} minutes` });
  const set = (change: Partial<RecorderSettings>) => settings && void recorder.set({ ...settings, ...change });
</script>

{#if settings && recorder.status?.supported}
  <section class="box" aria-labelledby="buf-h">
    <h2 id="buf-h">Buffer settings</h2>
    <div class="row">
      <Select label="Hold the last" value={String(settings.buffer_min)} options={LENGTHS.map(inMinutes)} disabled={recorder.busy} onchange={(v) => set({ buffer_min: Number(v) })} />
      <Select
        label="Save at once"
        value={String(settings.save_min)}
        options={[1, ...LENGTHS].filter((n) => n <= settings.buffer_min).map(inMinutes)}
        disabled={recorder.busy}
        onchange={(v) => set({ save_min: Number(v) })}
      />
      <Select
        label="Shortcut to save"
        value={settings.shortcut ?? 'off'}
        options={[...SHORTCUTS.map((keys) => ({ value: keys, label: keys })), { value: 'off', label: 'Off' }]}
        disabled={recorder.busy}
        onchange={(v) => set({ shortcut: v === 'off' ? null : v })}
      />
    </div>
    {#if settings.buffer_min === 60}
      <p class="note">An hour is about {Math.round(3_600_000 / (recorder.status.interval_ms || 10_000))} pictures, so it uses more of the space for recordings.</p>
    {/if}
    <Toggle
      label="Keep project sessions"
      description="While the buffer is on and the tracker sees work on a project, that footage stays, from ten minutes before the first sign of work to ten minutes after the last. It is deleted after a week unless you keep it."
      checked={settings.keep_sessions}
      disabled={recorder.busy}
      onchange={(on) => set({ keep_sessions: on })}
    />
    {#if settings.keep_sessions && !daemon.recording}
      <p class="note">The tracker is not recording right now, so no session is recognized. Save clips yourself, or keep everything from now on.</p>
    {/if}
    <p class="note">The shortcut belongs to Parallax only while the buffer is on.</p>
  </section>
{/if}

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  h2 {
    font-size: var(--text-card);
  }
  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: var(--s-3);
  }
  .note {
    font-size: 13px;
    color: var(--muted);
  }
</style>
