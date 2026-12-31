<script lang="ts">
  import { Button, Icon, Toggle } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import type { Loader } from '../loader.svelte';
  import SampleNote from '../SampleNote.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { PrivacyChoices } from '$lib/privacy';
  import { openWebsite } from './site';

  type Props = { profile: Loader<SettingsSummary> };
  let { profile }: Props = $props();

  const sample = extraSource.kind === 'sample';

  // Absent while the tracker can't be reached, or is one without this setting.
  const windowKinds = $derived(daemon.status?.reachable ? daemon.status.window_kinds : null);
  let noting = $state(false);
  $effect(() => {
    noting = windowKinds === true;
  });

  async function setWindowKinds(on: boolean) {
    if (!(await daemon.setWindowKinds(on))) noting = !on;
  }

  const programs = $derived(daemon.status?.reachable ? daemon.status.programs : null);
  let keeping = $state(false);
  let deleted = $state(false);
  let asking = $state(false);
  $effect(() => {
    keeping = programs === true;
  });

  async function setPrograms(on: boolean) {
    deleted = false;
    if (!(await daemon.setPrograms(on))) keeping = !on;
  }

  async function deletePrograms() {
    asking = false;
    deleted = await daemon.deletePrograms();
  }

  const IN_LOG = [
    'Times of events.',
    'The class of the front window, and a recognized agent app when there is one.',
    'Project names.',
    'Paths of saved, edited and committed files, relative to the project.',
    "Line counts, commit ids and git's commit dates.",
    'Word counts for prompts, answers and replies.',
    'Model and agent names, and session ids, where the agent\'s log has them.',
    'Which seconds had input (keyboard and mouse together, not the keys).',
    'How many words of a file or docs page were on screen, from the editor plugin or browser extension.',
    'What a window is for, such as a video or a code review, if you turn that on.'
  ];
  const NOT_IN_LOG = [
    'Your code.',
    "The text of your prompts or of the agent's replies.",
    'Window titles and web addresses.',
    'Pictures of your screen. Those exist only once you turn the replay buffer on, on the Recording page, and stay out of the log.'
  ];
</script>

<SettingsSection id="privacy" title="Privacy" about={['What Parallax records on this computer, and how to limit it.']}>
  <PrivacyChoices />
</SettingsSection>

{#if windowKinds != null}
  <SettingsSection id="windows" title="What windows are for">
    <Toggle
      bind:checked={noting}
      label="Note what known windows are for"
      description="Such as a video, a chat or a code review, told from fixed lists on this computer. Only that word is logged and uploaded, never the title, address or program name. It changes no time."
      disabled={daemon.busy}
      onchange={setWindowKinds}
    />
  </SettingsSection>
{/if}

{#if programs != null}
  <SettingsSection id="programs" title="Programs in front">
    <Toggle
      bind:checked={keeping}
      label="Keep which programs were in front"
      description="Their names and for how long, by hour, so Today can show them. No window titles or addresses. It stays on this computer, is never uploaded, and is deleted after 90 days."
      disabled={daemon.busy}
      onchange={setPrograms}
    />
    <div class="set-actions">
      {#if asking}
        <Button size="sm" disabled={daemon.busy} onclick={() => void deletePrograms()}>Yes, delete it</Button>
        <Button size="sm" variant="ghost" onclick={() => (asking = false)}>Keep it</Button>
      {:else}
        <Button size="sm" disabled={daemon.busy} onclick={() => (asking = true)}>Delete what was kept</Button>
      {/if}
    </div>
    {#if deleted}<p class="set-hint" role="status">Deleted.</p>{/if}
  </SettingsSection>
{/if}

<SettingsSection id="recorded" title="What is recorded">
  <div class="set-two">
    <div class="list-well">
      <h3 class="set-h">In the log</h3>
      <ul class="set-list marked">
        {#each IN_LOG as line (line)}<li><Icon name="check" size={14} />{line}</li>{/each}
      </ul>
    </div>
    <div class="list-well">
      <h3 class="set-h">Not in the log</h3>
      <ul class="set-list marked">
        {#each NOT_IN_LOG as line (line)}<li><Icon name="close" size={14} />{line}</li>{/each}
      </ul>
    </div>
  </div>
  <p class="set-hint">
    Project names and file paths can still reveal what you are working on. Treat the log as private.
    <button type="button" class="set-link" onclick={() => void openWebsite('/docs/privacy/')}>Read the full privacy page</button>
  </p>

  <div class="set-sub">
    <h3 class="set-h">Optional signals</h3>
    <p class="set-text">Browser context is off by default.</p>
    {#if sample}<SampleNote what="The token statistics values below" />{/if}
    <dl class="set-facts spaced">
      <div>
        <dt>Documentation context in the browser</dt>
        <dd>Set in the browser extension, which is not published yet</dd>
      </div>
      <div>
        <dt>Token statistics</dt>
        <dd>
          {#if profile.state.status === 'ready'}{profile.state.data.tokens.on ? (profile.state.data.tokens.public ? 'Collected and shown publicly' : 'Collected, not shown publicly') : 'Off'}
          {:else if profile.state.status === 'loading'}Loading
          {:else}Could not be loaded{/if}
        </dd>
      </div>
    </dl>
    <p class="set-hint">These are account settings kept on the server, so they are changed on the website.</p>
    <div class="set-actions">
      <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/#tracking')}>Change on the website</Button>
    </div>
  </div>
</SettingsSection>

<style>
  .list-well {
    padding: var(--s-4);
    border-radius: var(--r-control);
    background: var(--well);
  }
  .marked li {
    display: flex;
    gap: var(--s-2);
    padding: 4px 0;
  }
  .marked li :global(svg) {
    flex: none;
    margin-top: 3px;
    color: var(--ink);
  }
</style>
