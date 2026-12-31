<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, toast } from '$lib/ui';
  import { updateCheck, updateInstall } from '$lib/ipc';
  import { updates } from '$lib/stores/update.svelte';
  import { osName } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  const status = $derived(daemon.status);
  const info = $derived(daemon.info);
  const archLabel = (arch: string) => (arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch);

  const own = $derived(updates.status);
  const ownText = $derived.by(() => {
    switch (own?.state) {
      case 'current': return 'Up to date';
      case 'checking': return 'Checking';
      case 'downloading': return `Downloading ${own.version}`;
      case 'ready': return `${own.version} is ready`;
      case 'failed': return 'Could not check';
      case 'off': return 'Off in this build';
      default: return 'Not checked yet';
    }
  });
  let busy = $state(false);
  onMount(() => updates.watch());

  async function act() {
    busy = true;
    try {
      if (own?.state === 'ready') await updateInstall();
      else updates.status = await updateCheck();
    } catch (reason) {
      toast.error('Could not update Parallax', reason instanceof Error ? reason.message : 'The app could not do that.');
    } finally {
      busy = false;
    }
  }
</script>

<SettingsSection
  id="about"
  title="About"
  about={[
    'The app looks for a newer version on GitHub, checks its signature and installs it while no window is open and nothing is being recorded.',
    'The tracker updates separately. This page only shows what it reports.',
    'Links open in your browser and only go to parallax.dino.icu.'
  ]}
>
  <dl class="set-facts">
    <div><dt>App version</dt><dd class="mono">{info?.app_version ?? 'Not available'}</dd></div>
    <div><dt>App update</dt><dd aria-live="polite">{ownText}</dd></div>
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
    {#if own && own.state !== 'off'}
      <Button size="sm" disabled={busy || own.state === 'checking' || own.state === 'downloading'} onclick={() => void act()}>
        {own.state === 'ready' ? 'Restart and update' : 'Check for updates'}
      </Button>
    {/if}
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/credits/')}>Credits and licence</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/counting-rule/')}>How time is counted</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/')}>parallax.dino.icu</Button>
  </div>
</SettingsSection>
