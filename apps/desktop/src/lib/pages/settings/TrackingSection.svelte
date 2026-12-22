<script lang="ts">
  import { Button } from '$lib/ui';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';
</script>

<SettingsSection
  id="tracking"
  title="Tracking comparison"
  description="Replay one past day under a different counting rule. The replay runs on the website, not in this app."
>
  <div class="set-sub">
    <h3 class="set-h">The rules you can compare</h3>
    <ul class="set-list">
      <li>V10 · Current rule</li>
      <li>V9 · Legacy estimate</li>
      <li>V8 · Legacy estimate</li>
    </ul>
  </div>

  <div class="set-sub">
    <h3 class="set-h">What the replay does and does not change</h3>
    <p class="set-text">
      The replay is a preview. It does not change your saved totals, public stats, or submitted hours. This app does not show the result.
    </p>
    <p class="set-text">
      The website also flags reading or thinking time that fell outside the automatic estimate on at least one device. It calls this a temporary pilot evidence flag, not a fraud finding or a penalty.
    </p>
  </div>

  <div class="set-actions">
    <Button variant="primary" icon="external" onclick={() => void openWebsite('/app/settings/#tracking')}>Compare a day on the website</Button>
    <Button size="sm" onclick={() => void openWebsite('/docs/counting-rule/')}>How time is counted</Button>
  </div>
</SettingsSection>
