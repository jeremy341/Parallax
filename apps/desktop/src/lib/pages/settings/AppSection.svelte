<script lang="ts">
  import { Toggle, slideSelected, toast } from '$lib/ui';
  import { setAutostart } from '$lib/ipc';
  import { theme } from '$lib/theme.svelte';
  import { daemon } from '$lib/stores/daemon.svelte';
  import SettingsSection from './SettingsSection.svelte';

  const info = $derived(daemon.info);

  let autostart = $state(false);
  let autostartBusy = $state(false);
  let autostartError = $state<string | null>(null);
  $effect(() => {
    if (info && !autostartBusy) autostart = info.autostart;
  });

  const MODES = [
    { id: 'system', label: 'System' },
    { id: 'light', label: 'Light' },
    { id: 'dark', label: 'Dark' }
  ] as const;

  // Radio group: arrows move and choose, only the chosen option is in the tab order.
  function onModeKey(event: KeyboardEvent) {
    const i = MODES.findIndex((m) => m.id === theme.mode);
    const step = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = MODES[(i + step + MODES.length) % MODES.length];
    theme.setMode(next.id);
    (event.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-mode="${next.id}"]`)?.focus();
  }

  async function changeAutostart(on: boolean) {
    autostartBusy = true;
    autostartError = null;
    try {
      const next = await setAutostart(on);
      autostart = next.autostart;
      if (daemon.info) daemon.info = next;
    } catch (reason) {
      autostart = !on;
      autostartError = reason instanceof Error ? reason.message : 'The app could not change this.';
      toast.error('Could not change start at login', autostartError);
    } finally {
      autostartBusy = false;
    }
  }
</script>

<SettingsSection
  id="app"
  title="App"
  about={[
    'This is the desktop app. The tracker is a separate program that keeps running without it.',
    "Appearance: System follows your computer's light or dark setting.",
    'The close button hides Parallax in the system tray. The app keeps running there, and so does the tracker. To quit the app, use Quit in the tray menu or the tray window. Quitting the app does not stop the tracker.'
  ]}
>
  <div class="set-rows">
    <div class="set-row">
      <div class="set-row-text">
        <span class="set-label" id="appearance-label">Appearance</span>
      </div>
      <div class="set-control">
        <div class="set-seg" role="radiogroup" aria-labelledby="appearance-label" tabindex="-1" onkeydown={onModeKey} use:slideSelected>
          {#each MODES as m (m.id)}
            <button
              type="button"
              role="radio"
              data-mode={m.id}
              aria-checked={theme.mode === m.id}
              tabindex={theme.mode === m.id ? 0 : -1}
              onclick={() => theme.setMode(m.id)}>{m.label}</button
            >
          {/each}
        </div>
      </div>
    </div>

    <div class="set-row">
      <Toggle
        label="Start Parallax when I sign in to this computer"
        description={info ? undefined : 'Waiting for the app to report its settings.'}
        bind:checked={autostart}
        disabled={!info || autostartBusy}
        onchange={(on) => void changeAutostart(on)}
      />
    </div>
    {#if autostartError}<p class="set-err" role="alert">{autostartError}</p>{/if}
    {#if daemon.mock}<p class="set-hint">Browser preview: this switch changes nothing on your computer.</p>{/if}

    <div class="set-row">
      <div class="set-row-text">
        <span class="set-label">Closing the window</span>
        <span class="set-row-hint">Hides Parallax in the system tray. Quitting the app does not stop the tracker.</span>
      </div>
    </div>
  </div>
</SettingsSection>
