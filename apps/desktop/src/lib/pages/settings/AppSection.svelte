<script lang="ts">
  import { onMount } from 'svelte';
  import { Select, Toggle, toast } from '$lib/ui';
  import { floatGet, floatSet, noticeGet, noticeSet, pauseShortcutGet, pauseShortcutSet, setAutostart } from '$lib/ipc';
  import { theme } from '$lib/theme.svelte';
  import { daemon } from '$lib/stores/daemon.svelte';
  import type { PauseShortcut } from '$lib/extras/types';
  import SettingsSection from './SettingsSection.svelte';

  const info = $derived(daemon.info);

  let autostart = $state(false);
  let autostartBusy = $state(false);
  let autostartError = $state<string | null>(null);
  $effect(() => {
    if (info && !autostartBusy) autostart = info.autostart;
  });

  let float = $state(false);
  let floatBusy = $state(true);
  onMount(async () => {
    try {
      float = await floatGet();
      floatBusy = false;
    } catch {
      // The switch stays off limits: its value is not known.
    }
  });

  async function changeFloat(on: boolean) {
    floatBusy = true;
    try {
      float = await floatSet(on);
    } catch (reason) {
      float = !on;
      toast.error('Could not change the floating window', reason instanceof Error ? reason.message : 'The app could not change this.');
    } finally {
      floatBusy = false;
    }
  }

  let keys = $state<PauseShortcut | null>(null);
  onMount(async () => {
    try {
      keys = await pauseShortcutGet();
    } catch {
      // The row stays away: its value is not known.
    }
  });

  async function changeKeys(shortcut: string | null, duration: PauseShortcut['duration']) {
    try {
      keys = await pauseShortcutSet(shortcut, duration);
    } catch (reason) {
      toast.error('Could not change the shortcut', reason instanceof Error ? reason.message : 'The app could not change this.');
      keys = await pauseShortcutGet();
    }
  }

  const PAUSES = [
    { value: 'half_hour', label: '30 minutes' },
    { value: 'hour', label: '1 hour' },
    { value: 'tomorrow', label: 'Until tomorrow' }
  ];

  let tell = $state(true);
  let tellBusy = $state(true);
  onMount(async () => {
    try {
      tell = await noticeGet();
      tellBusy = false;
    } catch {
      // The switch stays off limits: its value is not known.
    }
  });

  async function changeTell(on: boolean) {
    tellBusy = true;
    try {
      tell = await noticeSet(on);
    } catch (reason) {
      tell = !on;
      toast.error('Could not change notifications', reason instanceof Error ? reason.message : 'The app could not change this.');
    } finally {
      tellBusy = false;
    }
  }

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
    <div class="set-row block">
      <span class="set-label" id="appearance-label">Appearance</span>
      <div class="looks" role="radiogroup" aria-labelledby="appearance-label" tabindex="-1" onkeydown={onModeKey}>
        {#each MODES as m (m.id)}
          <button
            type="button"
            role="radio"
            data-mode={m.id}
            aria-checked={theme.mode === m.id}
            tabindex={theme.mode === m.id ? 0 : -1}
            onclick={() => theme.setMode(m.id)}
          >
            <!-- A small drawing of the window in that look. System is half of each. -->
            <span class="preview" aria-hidden="true">
              {#each m.id === 'system' ? ['light', 'dark'] : [m.id] as look (look)}
                <span class="win {look}"><i></i><span><i></i><i></i></span></span>
              {/each}
            </span>
            <span class="pick"><i aria-hidden="true"></i>{m.label}</span>
          </button>
        {/each}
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

    {#if info?.os === 'windows'}
      <div class="set-row">
        <Toggle
          label="Tell me when pictures are asked for"
          description="A Windows notification, only while picture checks are on."
          bind:checked={tell}
          disabled={tellBusy}
          onchange={(on) => void changeTell(on)}
        />
      </div>
    {/if}

    <div class="set-row">
      <Toggle
        label="Floating timer window"
        description="A small window that stays on top, with today's time, your daily target and the focus timer. Screen captures leave it out."
        bind:checked={float}
        disabled={floatBusy}
        onchange={(on) => void changeFloat(on)}
      />
    </div>

    {#if keys}
      <div class="set-row">
        <div class="set-row-text">
          <span class="set-label">Pause and resume shortcut</span>
          <span class="set-row-hint">Works in any program while this app runs, and says what it did.</span>
        </div>
        <div class="set-control">
          <Select
            label="Shortcut"
            options={[{ value: '', label: 'Off' }, ...keys.choices.map((k) => ({ value: k, label: k }))]}
            value={keys.shortcut ?? ''}
            onchange={(v) => void changeKeys(v || null, keys!.duration)}
          />
          {#if keys.shortcut}
            <Select label="Pauses for" options={PAUSES} value={keys.duration} onchange={(v) => void changeKeys(keys!.shortcut, v as PauseShortcut['duration'])} />
          {/if}
        </div>
        {#if keys.problem}<p class="set-err" role="alert">{keys.problem}</p>{/if}
      </div>
    {/if}

    <div class="set-row">
      <div class="set-row-text">
        <span class="set-label">Closing the window</span>
        <span class="set-row-hint">Hides Parallax in the system tray. Quitting the app does not stop the tracker.</span>
      </div>
    </div>
  </div>
</SettingsSection>

<style>
  .looks {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 180px));
    gap: var(--s-3);
    margin-top: var(--s-3);
  }
  .looks button {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-2);
    border: 0;
    border-radius: 12px;
    background: var(--well);
    color: var(--muted);
    text-align: left;
    cursor: pointer;
    transition:
      color var(--m-out) var(--ease),
      scale var(--m-out) var(--ease);
  }
  .looks button:hover,
  .looks button[aria-checked='true'] {
    color: var(--ink);
  }
  .looks button[aria-checked='true'] {
    box-shadow: inset 0 0 0 2px var(--accent);
    font-weight: 600;
  }
  /* The two looks are drawn side by side whatever the app is set to, so their colours are written out here: each
     is that look's canvas, card, muted and accent from app.css. */
  .preview {
    position: relative;
    display: block;
    height: 72px;
    overflow: hidden;
    border-radius: var(--r-block);
  }
  .win {
    position: absolute;
    inset: 0;
    display: flex;
    gap: 6px;
    padding: 7px;
    background: var(--c-bg);
  }
  .win.light {
    --c-bg: #f5f4f2;
    --c-card: #ffffff;
    --c-line: #dedbd6;
    --c-accent: #d9702f;
  }
  .win.dark {
    --c-bg: #0e0e0f;
    --c-card: #19191b;
    --c-line: #33333a;
    --c-accent: #e8813f;
  }
  .win + .win {
    clip-path: polygon(62% 0, 100% 0, 100% 100%, 38% 100%);
  }
  .win > i {
    width: 18%;
    border-radius: 3px;
    background: var(--c-line);
  }
  .win > span {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 5px;
  }
  .win > span i {
    flex: 1;
    border-radius: 4px;
    background: var(--c-card);
  }
  .win > span i:first-child {
    background:
      linear-gradient(var(--c-accent), var(--c-accent)) 7px 60% / 60% 5px no-repeat,
      var(--c-card);
  }
  .pick {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: 0 var(--s-1);
    font-size: var(--text-md);
  }
  .pick i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--neutral);
  }
  button[aria-checked='true'] .pick i {
    box-shadow: inset 0 0 0 3px var(--accent);
  }
  @media (prefers-reduced-motion: no-preference) {
    .looks button:active {
      scale: 0.98;
      transition-duration: var(--m-press);
    }
  }
  @media (forced-colors: active) {
    .looks button[aria-checked='true'] {
      outline: 2px solid Highlight;
    }
    .preview {
      display: none;
    }
  }
</style>
