<script lang="ts">
  import { MOCK_STATES, currentMockState, setMockState, type MockName } from '$lib/ipc';
  import { daemon } from '$lib/stores/daemon.svelte';

  /** Dev tool: only in `npm run dev`, only in a plain browser (no Tauri). Never in a built app. */
  const show = import.meta.env.DEV;

  let value = $state<MockName>(currentMockState());

  function change(e: Event) {
    value = (e.currentTarget as HTMLSelectElement).value as MockName;
    setMockState(value);
    void daemon.refresh();
  }
</script>

{#if show && daemon.mock}
  <div class="mock" title="No real tracker is connected. Everything about the tracker on this screen is made up.">
    <label for="mock-state">Mock tracker</label>
    <select id="mock-state" {value} onchange={change}>
      {#each MOCK_STATES as m (m)}<option value={m}>{m}</option>{/each}
    </select>
  </div>
{/if}

<style>
  .mock {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    font-size: var(--text-xs);
    color: var(--muted);
  }
  select {
    min-width: 0;
    height: 24px;
    padding: 0 4px;
    background: var(--surface);
    border: 0;
    border-radius: 6px;
    color: var(--ink);
    font-size: var(--text-xs);
  }
</style>
