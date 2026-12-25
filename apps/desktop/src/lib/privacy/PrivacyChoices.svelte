<script lang="ts">
  import { Button } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import StatusDot from '$lib/shell/StatusDot.svelte';
  import TrackerControls from '$lib/pages/TrackerControls.svelte';
  import { openWebsite } from '$lib/pages/settings/site';

  /**
   * Pause and tracking work through the tracker's local API. It has nothing for excluded folders or the reading
   * preference, so those two are marked as not in the app and point at what does work. No control here may look
   * as if it changed something when it did not.
   */
  const uid = $props.id();
</script>

<div class="choices">
  <section aria-labelledby="{uid}-tracking">
    <h3 id="{uid}-tracking">Pause and tracking</h3>
    <p class="status" role="status"><StatusDot tone={daemon.tone} /><span>{daemon.headline}</span></p>
    <TrackerControls />
    {#if daemon.phase === 'down'}
      <div><Button size="sm" loading={daemon.busy} onclick={() => daemon.startTracker()}>Start tracker</Button></div>
    {/if}
    <p class="desc">While paused or off, no activity is logged, and a commit made in that time is dropped.</p>
  </section>

  <section aria-labelledby="{uid}-folders">
    <h3 id="{uid}-folders">Excluded folders <span class="later">Not in the app yet</span></h3>
    <p class="desc">
      The app cannot list or change excluded folders. The tracker can, from a terminal, and it applies from the next
      thing it sees:
    </p>
    <ul class="commands">
      <li><code class="selectable">parallax exclude PATH</code> leaves a folder and its subfolders out.</li>
      <li><code class="selectable">parallax exclude --list</code> shows what is left out.</li>
      <li><code class="selectable">parallax exclude --remove PATH</code> records it again.</li>
    </ul>
    <p class="desc">
      What was recorded before stays. A whole drive, or a folder that holds your home folder, is refused.
    </p>
  </section>

  <section aria-labelledby="{uid}-reading">
    <h3 id="{uid}-reading">Reading estimate <span class="later">Not in the app yet</span></h3>
    <p class="desc">
      Short reading or thinking estimates are part of the counting rule and have no switch. One optional signal, quiet
      Markdown reading, is off by default. The current rule does not count it. It is an account setting, changed on the
      website.
    </p>
    <div>
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#tracking')}>Open website settings</Button>
    </div>
  </section>
</div>

<style>
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    min-width: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    min-width: 0;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--s-1) var(--s-3);
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
    color: var(--ink);
  }
  .later {
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
  }
  .status {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: 14px;
  }
  .desc {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    max-width: 62ch;
    text-wrap: pretty;
  }
  .commands {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    color: var(--muted);
  }
  .commands li {
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }
  .commands li:first-child {
    border-top: 0;
  }
  code {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--ink);
    margin-right: 6px;
    overflow-wrap: anywhere;
  }
</style>
