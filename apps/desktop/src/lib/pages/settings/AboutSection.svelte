<script lang="ts">
  import { Button } from '$lib/ui';
  import { osName } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  const info = $derived(daemon.info);
  const archLabel = (arch: string) => (arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch);
</script>

<SettingsSection id="about" title="About" description="Parallax is open source.">
  <dl class="set-facts">
    <div><dt>App version</dt><dd class="mono">{info?.app_version ?? 'Not available'}</dd></div>
    <div><dt>System</dt><dd>{info ? `${osName(info.os)} · ${archLabel(info.arch)}` : 'Not available'}</dd></div>
    <div><dt>Licence</dt><dd>AGPL-3.0</dd></div>
  </dl>
  <p class="set-text spaced">
    Parallax is built on Hack Club's Kairos, which is also AGPL-3.0. The credits page names the original source and what changed.
  </p>
  <div class="set-actions">
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/credits/')}>Credits and licence</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/docs/counting-rule/')}>How time is counted</Button>
    <Button size="sm" icon="external" onclick={() => void openWebsite('/')}>parallax.dino.icu</Button>
  </div>
  <p class="set-hint">Links open in your browser and only go to parallax.dino.icu.</p>
</SettingsSection>
