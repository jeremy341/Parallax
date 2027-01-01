<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { dashboard } from '$lib/data/dashboard.svelte';
  import { brandColour } from '$lib/data/brand';
  import { daysAgo, heardFrom, type LocalReport } from '$lib/data/local';
  import { getSource, readLocalReport } from '$lib/data/source';
  import { Button, ErrorState, Icon, Skeleton } from '$lib/ui';
  import { AGENT_APPS, agentName } from '../agent-apps';
  import { Loader } from '../loader.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  // Editor names from the tracker's editor detection. Nothing here says whether one is installed: the tracker's log
  // only says which have reported.
  const EDITORS = [
    'VS Code',
    'Cursor',
    'Windsurf',
    'Antigravity',
    'VSCodium',
    'Trae',
    'IntelliJ IDEA',
    'PyCharm',
    'WebStorm',
    'GoLand',
    'RustRover',
    'RubyMine',
    'PhpStorm',
    'CLion',
    'DataGrip',
    'Rider'
  ];

  dashboard.ensure(page.url); // settles which source the app reads
  const local = getSource().kind === 'local';
  const loader = new Loader<LocalReport>(readLocalReport);
  onMount(() => {
    if (local) void loader.load();
  });
</script>

<SettingsSection
  id="tools"
  title="Tools"
  about={[
    local
      ? 'Which agent apps and editor plugins have reported to the tracker on this computer in the last 90 days. It reads this from its own log and does not check what is installed.'
      : 'The editors Parallax has names for and the agent apps it can read. A browser cannot tell which have reported.',
    'Editor plugins that send WakaTime-compatible heartbeats need an editor key.'
  ]}
>
  {#if !local}
    <div class="set-note" role="note">
      <Icon name="info" size={15} />
      <span><strong>Detection is only available in the app.</strong> None of these is shown as connected.</span>
    </div>

    <div class="set-sub">
      <h3 class="set-h">Editors</h3>
      <p class="set-names">{EDITORS.join(' · ')}</p>
    </div>

    <div class="set-sub">
      <h3 class="set-h">Agent apps</h3>
      <p class="set-names">{AGENT_APPS.join(' · ')}</p>
    </div>
  {:else if loader.state.status === 'loading'}
    <div aria-busy="true">
      <span class="sr-only" role="status">Reading what the tracker has heard from</span>
      <Skeleton lines={4} />
    </div>
  {:else if loader.state.status === 'error'}
    <ErrorState
      title="What the tracker has heard from could not be read"
      message={loader.state.message}
      onretry={() => void loader.load()}
    />
  {:else}
    {@const now = new Date()}
    {@const agents = heardFrom(loader.state.data.heard.agents, AGENT_APPS, agentName)}
    {@const editors = heardFrom(loader.state.data.heard.editors, EDITORS)}
    {@const quiet = AGENT_APPS.filter((name) => !agents.some((a) => a.name === name))}
    <div class="set-sub">
      <h3 class="set-h">Agent apps</h3>
      {#if agents.length}
        <ul class="heard">
          {#each agents as a (a.name)}
            <li><span class="who"><i style:background={brandColour('editor', a.name) ?? 'var(--neutral)'} aria-hidden="true"></i>{a.name}</span><span class="when">Last heard from {daysAgo(a.at, now)}</span></li>
          {/each}
        </ul>
        <p class="set-text">Nothing from: {quiet.join(' · ')}</p>
      {:else}
        <p class="set-text">No agent app has reported in the last 90 days. The tracker reads their logs by itself: run one, then look again. It can read {AGENT_APPS.join(', ')}.</p>
      {/if}
    </div>

    <div class="set-sub">
      <h3 class="set-h">Editor plugins</h3>
      {#if editors.length}
        <ul class="heard">
          {#each editors as e (e.name)}
            <li><span class="who"><i style:background={brandColour('editor', e.name) ?? 'var(--neutral)'} aria-hidden="true"></i>{e.name}</span><span class="when">Last heard from {daysAgo(e.at, now)}</span></li>
          {/each}
        </ul>
      {:else}
        <p class="set-text">No editor plugin has reported in the last 90 days.</p>
      {/if}
      <p class="set-text">Time in an editor window is counted without a plugin. A plugin adds which project and language it was.</p>
      <div class="set-actions">
        <Button size="sm" icon="refresh" onclick={() => void loader.load()}>Look again</Button>
      </div>
    </div>
  {/if}

  <div class="set-sub">
    <h3 class="set-h">Editor key</h3>
    <p class="set-text">The website creates the key and shows it once. Any earlier key stops working when a new one is made.</p>
    <div class="set-actions">
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#editor')}>Manage the editor key on the website</Button>
    </div>
  </div>
</SettingsSection>

<style>
  .heard {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 240px), 1fr));
    gap: var(--s-2);
    margin: 0 0 var(--s-3);
    padding: 0;
    list-style: none;
  }
  .heard li {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--s-3) var(--s-4);
    border-radius: var(--r-control);
    background: var(--well);
    font-size: var(--text-md);
  }
  .who {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    font-weight: 600;
  }
  .who i {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2px;
  }
  .when {
    color: var(--muted);
    font-size: var(--text-sm);
  }
</style>
