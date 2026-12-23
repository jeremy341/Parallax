<script lang="ts">
  import { Button } from '$lib/ui';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';
</script>

<SettingsSection
  id="tracking"
  title="Tracking comparison"
  about={[
    'Replay one past day under a different counting rule. The replay runs on the website, not in this app.',
    'The rules you can compare: V10, the current rule, and V9 and V8, which are legacy estimates.',
    'The website also flags reading or thinking time that fell outside the automatic estimate on at least one device. It calls this a temporary pilot evidence flag, not a fraud finding or a penalty.'
  ]}
>
  <p class="set-text">Replay one past day under V10 (the current rule), V9 or V8 (legacy estimates), on the website.</p>
  <p class="set-text">
    The replay is a preview. It does not change your saved totals, public stats, or submitted hours. This app does not show the result.
  </p>
  <div class="set-actions">
    <Button icon="external" onclick={() => void openWebsite('/app/settings/#tracking')}>Compare a day on the website</Button>
    <Button variant="ghost" onclick={() => void openWebsite('/docs/counting-rule/')}>How time is counted</Button>
  </div>
</SettingsSection>
