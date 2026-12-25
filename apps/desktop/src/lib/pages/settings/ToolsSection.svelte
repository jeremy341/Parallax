<script lang="ts">
  import { Button, Icon } from '$lib/ui';
  import { AGENT_APPS } from '../agent-apps';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  // Editor names from the tracker's editor detection. Nothing here reports whether one is installed or in use:
  // the app cannot ask the tracker that yet.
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
</script>

<SettingsSection
  id="tools"
  title="Tools"
  about={[
    'The editors Parallax has names for and the agent apps it can read. The app cannot detect them yet, so none is shown as connected.',
    'Editor plugins that send WakaTime-compatible heartbeats need an editor key.'
  ]}
>
  <div class="set-note" role="note">
    <Icon name="info" size={15} />
    <span><strong>Detection not available in the app yet.</strong> The app does not check which of these are installed or in use. The tracker reads agent logs on its own, except in local mode.</span>
  </div>

  <div class="set-sub">
    <h3 class="set-h">Editors</h3>
    <p class="set-names">{EDITORS.join(' · ')}</p>
  </div>

  <div class="set-sub">
    <h3 class="set-h">Agent apps</h3>
    <p class="set-names">{AGENT_APPS.join(' · ')}</p>
  </div>

  <div class="set-sub">
    <h3 class="set-h">Editor key</h3>
    <p class="set-text">The website creates the key and shows it once. Any earlier key stops working when a new one is made.</p>
    <div class="set-actions">
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#editor')}>Manage the editor key on the website</Button>
    </div>
  </div>
</SettingsSection>
