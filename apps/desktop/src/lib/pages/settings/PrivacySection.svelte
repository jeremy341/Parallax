<script lang="ts">
  import { Button, Pill } from '$lib/ui';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import type { Loader } from '../loader.svelte';
  import SampleNote from '../SampleNote.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import PrivacyChoicesSlot from './PrivacyChoicesSlot.svelte';
  import { openWebsite } from './site';

  type Props = { profile: Loader<SettingsSummary> };
  let { profile }: Props = $props();

  const sample = extraSource.kind === 'sample';
  const yesNo = (b: boolean) => (b ? 'On' : 'Off');
</script>

<SettingsSection id="privacy" title="Privacy" description="What Parallax records on this computer, and how to limit it.">
  <PrivacyChoicesSlot />

  <div class="set-sub">
    <h3 class="set-h">What is recorded</h3>
    <div class="set-two">
      <div>
        <h4 class="set-h">In the log</h4>
        <ul class="set-list">
          <li>Times of events.</li>
          <li>The class of the front window, and a recognized agent app when there is one.</li>
          <li>Project names.</li>
          <li>Paths of saved, edited and committed files, relative to the project.</li>
          <li>Line counts, commit ids and git's commit dates.</li>
          <li>Word counts for prompts, answers and replies.</li>
          <li>Model and agent names, and session ids, where the agent's log has them.</li>
          <li>Which seconds had input (keyboard and mouse together, not the keys).</li>
        </ul>
      </div>
      <div>
        <h4 class="set-h">Not in the log</h4>
        <ul class="set-list">
          <li>Your code.</li>
          <li>The text of your prompts or of the agent's replies.</li>
          <li>Window titles and web addresses.</li>
          <li>Screenshots or recordings. Recording does not exist yet; see the Recording page.</li>
        </ul>
      </div>
    </div>
    <p class="set-hint">
      Project names and file paths can still reveal what you are working on. Treat the log as private.
      <button type="button" class="set-link" onclick={() => void openWebsite('/docs/privacy/')}>Read the full privacy page</button>
    </p>
  </div>

  <div class="set-sub">
    <h3 class="set-h">Optional signals</h3>
    <p class="set-text">Quiet Markdown reading and browser context are off by default.</p>
    {#if sample}<SampleNote what="The on/off values below" />{/if}
    <dl class="set-facts spaced">
      <div>
        <dt>Quiet Markdown reading</dt>
        <dd>
          {#if profile.state.status === 'ready'}{yesNo(profile.state.data.markdown_reading)}
          {:else if profile.state.status === 'loading'}Loading
          {:else}Could not be loaded{/if}
        </dd>
      </div>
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

  <div class="set-sub">
    <h3 class="set-h">Leaving a folder out</h3>
    <p class="set-text">
      Run <code class="set-code">parallax exclude</code> in a terminal inside the folder to leave it out from then on. What was recorded before stays.
    </p>
  </div>

  <div class="set-sub">
    <h3 class="set-h">Pausing</h3>
    <p class="set-text">
      The tracker offers three pause lengths: 30 minutes, 1 hour, or until tomorrow. They are set by the tracker and cannot be changed here. Pause from the tray menu or the tray window.
    </p>
    <p class="set-text">While paused or off, nothing is recorded, and a commit made in that time is dropped.</p>
  </div>
</SettingsSection>
