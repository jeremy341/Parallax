<script lang="ts">
  import { Icon, slideSelected } from '$lib/ui';
  import { theme, type ThemeMode } from '$lib/theme.svelte';

  const MODES: { id: ThemeMode; label: string; icon: 'sun' | 'moon' | 'monitor' }[] = [
    { id: 'light', label: 'Light', icon: 'sun' },
    { id: 'dark', label: 'Dark', icon: 'moon' },
    { id: 'system', label: 'Match the system', icon: 'monitor' }
  ];
</script>

<div class="theme" role="group" aria-label="Appearance" use:slideSelected>
  {#each MODES as m (m.id)}
    <button type="button" aria-pressed={theme.mode === m.id} aria-label={m.label} title={m.label} onclick={() => theme.setMode(m.id)}>
      <Icon name={m.icon} size={15} />
    </button>
  {/each}
</div>

<style>
  .theme {
    position: relative;
    display: flex;
    gap: 2px;
    margin: 0 var(--s-1);
    padding: 2px;
    border: 2px solid var(--line-strong);
    border-radius: var(--r-control);
  }
  button {
    position: relative;
    flex: 1;
    display: grid;
    place-items: center;
    height: 26px;
    border: 0;
    border-radius: 2px;
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      color var(--m-out) var(--ease),
      scale var(--m-out) var(--ease);
  }
  button:hover {
    color: var(--ink);
  }
  button[aria-pressed='true'] {
    color: var(--surface);
  }
  .theme:global([data-ind])::before,
  .theme:not(:global([data-ind])) button[aria-pressed='true'] {
    border-radius: 2px;
    background: var(--ink);
  }
  @media (prefers-reduced-motion: no-preference) {
    button:active {
      scale: 0.93;
      transition-duration: var(--m-press);
    }
  }
  @media (forced-colors: active) {
    button[aria-pressed='true'] {
      outline: 1px solid Highlight;
    }
  }
  @media (max-width: 899px) {
    .theme {
      flex-direction: column;
      margin: 0;
    }
    /* In a column, `flex: 1` would squash the buttons to their icons. */
    button {
      flex: none;
    }
  }
</style>
