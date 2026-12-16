<script lang="ts">
  import { Button, Icon } from '$lib/ui';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  // Names Parallax knows, taken from the tracker's own lists (editor detection and the tool-name table).
  // Nothing here reports whether one is installed or in use: the app cannot detect them yet.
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
  const AGENT_APPS = [
    'Claude Code',
    'Codex',
    'Cursor',
    'GitHub Copilot',
    'Copilot CLI',
    'Antigravity',
    'Gemini CLI',
    'Cline',
    'Roo Code',
    'Kilo',
    'opencode',
    'Qwen Code',
    'Pi',
    'Oh My Pi',
    'Hermes',
    'Amp'
  ];
</script>

<SettingsSection
  id="tools"
  title="Tools"
  description="The editors and agent apps Parallax has names for. The app cannot detect them yet, so none is shown as connected."
>
  <div class="set-note" role="note">
    <Icon name="info" size={15} />
    <span><strong>Detection not available in the app yet.</strong> The app does not check which of these are installed or in use. Nothing below is connected.</span>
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
    <p class="set-text">
      Editor plugins that send WakaTime-compatible heartbeats need an editor key. The website creates the key and shows it once. Any earlier key stops working when a new one is made.
    </p>
    <div class="set-actions">
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#editor')}>Manage the editor key on the website</Button>
    </div>
  </div>
</SettingsSection>
