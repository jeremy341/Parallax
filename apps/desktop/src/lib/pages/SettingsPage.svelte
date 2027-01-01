<script lang="ts">
  import { afterNavigate, replaceState } from '$app/navigation';
  import { onMount } from 'svelte';
  import { PageHeader } from '$lib/ui';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { Loader } from './loader.svelte';
  import { MOVED, SECTIONS, type SectionId } from './settings/sections';
  import AlertsSection from './settings/AlertsSection.svelte';
  import AppSection from './settings/AppSection.svelte';
  import AccountSection from './settings/AccountSection.svelte';
  import PrivacySection from './settings/PrivacySection.svelte';
  import ToolsSection from './settings/ToolsSection.svelte';
  import TrackingSection from './settings/TrackingSection.svelte';
  import DataSection from './settings/DataSection.svelte';
  import AboutSection from './settings/AboutSection.svelte';
  import SectionNav from './settings/SectionNav.svelte';
  import './settings/settings.css';

  // Server-backed profile data, shared by the Account and Privacy sections. Sample data until the app is connected.
  const profile = new Loader<SettingsSummary>(() => extraSource.settings());
  onMount(() => void profile.load());

  // One section at a time, chosen with the tabs. The choice lives in the address (?tab=privacy) so a reload or a link
  // from elsewhere in the app lands on the same section.
  const ids = SECTIONS.map((s) => s.id);
  const fromAddress = (): SectionId => {
    const t = new URLSearchParams(location.search).get('tab') ?? '';
    return ids.includes(t as SectionId) ? (t as SectionId) : (MOVED[t] ?? 'app');
  };
  let tab = $state<SectionId>('app');
  // Also runs when the tray sends an already open Settings page to another section.
  afterNavigate(() => {
    tab = fromAddress();
  });
  function onTab(id: SectionId) {
    const url = new URL(location.href);
    if (id === 'app') url.searchParams.delete('tab');
    else url.searchParams.set('tab', id);
    replaceState(url, {});
  }
</script>

<svelte:head><title>Settings · Parallax</title></svelte:head>

<div class="page">
  <PageHeader title="Settings" />

  <div class="set-layout">
    <SectionNav bind:value={tab} onchange={onTab} />

    <div role="tabpanel" id="settings-panel" aria-labelledby={`settings-tab-${tab}`}>
      <!-- Keyed, so the section that takes over fades up. -->
      {#key tab}
        <div class="set-panel">
          {#if tab === 'app'}<AppSection />{#if daemon.info?.os === 'windows'}<AlertsSection />{/if}<AboutSection />
          {:else if tab === 'account'}<AccountSection {profile} />
          {:else if tab === 'privacy'}<PrivacySection {profile} />
          {:else if tab === 'tools'}<ToolsSection />
          {:else}<TrackingSection /><DataSection />{/if}
        </div>
      {/key}
    </div>
  </div>
</div>
