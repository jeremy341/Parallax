<script lang="ts">
  import { Button } from '$lib/ui';
  import { osName } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  const status = $derived(daemon.status);
  const info = $derived(daemon.info);
  const archLabel = (arch: string) => (arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch);
</script>

<SettingsSection
  id="about"
  title="About"
  about={[
    'The tracker checks for signed updates on its own and installs them. This page only shows what it reports.',
    'Links open in your browser and only go to parallax.dino.icu.'
  ]}
>
  <dl class="set-facts">
    <div><dt>App version</dt><dd class="mono">{info?.app_version ?? 'Not available'}</dd></div>
    <div><dt>Tracker version</dt><dd class="mono">{status?.reachable ? (status.version ?? 'Unknown') : 'Not available'}</dd></div>
    <div>
      <dt>Tracker update</dt>
      <dd>
        {#if !status}Checking
        {:else if !status.reachable}Not known
        {:else if status.update_required}Required{status.update_min_version ? `, minimum ${status.update_min_version}` : ''}
        {:else if status.update}{status.update_latest_version ? `Version ${status.update_latest_version} available` : 'Available'}
        {:else}None reported{/if}
      </dd>
    </div>
    <div><dt>System</dt><dd>{info ? `${osName(info.os)} · ${archLabel(info.arch)}` : 'Not available'}</dd></div>
    <div><dt>Licence</dt><dd>AGPL-3.0</dd></div>
  </dl>
  {#if status?.update}<p class="set-text spaced">{status.update}</p>{/if}
  <p class="set-hint">
    Parallax is open source, built on Hack Club's Kairos, which is also AGPL-3.0. The credits page names the original source and what changed.
  </p>
  <div class="set-actions">
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/credits/')}>Credits and licence</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/counting-rule/')}>How time is counted</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/')}>parallax.dino.icu</Button>
  </div>
</SettingsSection>
