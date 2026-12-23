<script lang="ts">
  import { afterNavigate, replaceState } from '$app/navigation';
  import { onMount } from 'svelte';
  import { PageHeader, Tabs } from '$lib/ui';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import { Loader } from './loader.svelte';
  import { SECTIONS, type SectionId } from './settings/sections';
  import AppSection from './settings/AppSection.svelte';
  import AccountSection from './settings/AccountSection.svelte';
  import PrivacySection from './settings/PrivacySection.svelte';
  import ToolsSection from './settings/ToolsSection.svelte';
  import TrackingSection from './settings/TrackingSection.svelte';
  import DataSection from './settings/DataSection.svelte';
  import AboutSection from './settings/AboutSection.svelte';
  import './settings/settings.css';

  // Server-backed profile data, shared by the Account and Privacy sections. Sample data until the app is connected.
  const profile = new Loader<SettingsSummary>(() => extraSource.settings());
  onMount(() => void profile.load());

  // One section at a time, chosen with the tabs. The choice lives in the address (?tab=privacy) so a reload or a link
  // from elsewhere in the app lands on the same section.
  const ids = SECTIONS.map((s) => s.id);
  const fromAddress = (): SectionId => {
    const t = new URLSearchParams(location.search).get('tab') as SectionId | null;
    return t && ids.includes(t) ? t : 'app';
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

  <Tabs
    items={SECTIONS.map((s) => ({ id: s.id, label: s.label }))}
    bind:value={tab}
    label="Settings sections"
    idPrefix="settings"
    onchange={onTab}
  />

  <div class="set-panel" role="tabpanel" id="settings-panel" aria-labelledby={`settings-tab-${tab}`}>
    {#if tab === 'app'}<AppSection />
    {:else if tab === 'account'}<AccountSection {profile} />
    {:else if tab === 'privacy'}<PrivacySection {profile} />
    {:else if tab === 'tools'}<ToolsSection />
    {:else if tab === 'tracking'}<TrackingSection />
    {:else if tab === 'data'}<DataSection />
    {:else}<AboutSection />{/if}
  </div>
</div>
