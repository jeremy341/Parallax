<script lang="ts">
  import { Button, Icon } from '$lib/ui';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import type { Loader } from '../loader.svelte';
  import SampleNote from '../SampleNote.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { PrivacyChoices } from '$lib/privacy';
  import { openWebsite } from './site';

  type Props = { profile: Loader<SettingsSummary> };
  let { profile }: Props = $props();

  const sample = extraSource.kind === 'sample';

  const IN_LOG = [
    'Times of events.',
    'The class of the front window, and a recognized agent app when there is one.',
    'Project names.',
    'Paths of saved, edited and committed files, relative to the project.',
    "Line counts, commit ids and git's commit dates.",
    'Word counts for prompts, answers and replies.',
    'Model and agent names, and session ids, where the agent\'s log has them.',
    'Which seconds had input (keyboard and mouse together, not the keys).'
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
