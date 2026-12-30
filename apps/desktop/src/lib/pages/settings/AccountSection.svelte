<script lang="ts">
  import { Button, ErrorState, Skeleton, formatAgo } from '$lib/ui';
  import { extraSource, type SettingsSummary } from '$lib/data/extra';
  import { readSignin } from '$lib/ipc';
  import { daemon } from '$lib/stores/daemon.svelte';
  import type { Loader } from '../loader.svelte';
  import SampleNote from '../SampleNote.svelte';
  import SignInHelp from '../SignInHelp.svelte';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  type Props = { profile: Loader<SettingsSummary> };
  let { profile }: Props = $props();

  const sample = extraSource.kind === 'sample';
  const status = $derived(daemon.status);

  // What the tracker says about sign-in.
  type Account = { tone: 'ok' | 'warn' | 'danger' | 'neutral'; label: string; text: string; needsSignIn: boolean };
  const account = $derived.by<Account | null>(() => {
    const s = status;
    if (!s) return null;
    if (!s.reachable) {
      return {
        tone: 'neutral',
        label: 'Unknown',
        text: `${daemon.headline}. The app cannot tell whether this computer is signed in.`,
        needsSignIn: false
      };
    }
    if (s.token_rejected) {
      return {
        tone: 'danger',
        label: 'Rejected by the server',
        text: 'The server no longer accepts this computer. Time is not being uploaded until you sign in again.',
        needsSignIn: true
      };
    }
    if (s.local_only) {
      return {
        tone: 'neutral',
        label: 'Local mode',
        text: 'The tracker was started with --local. Time stays on this computer and there is no account.',
        needsSignIn: false
      };
    }
    if (s.username == null) {
      return { tone: 'warn', label: 'Not signed in', text: 'Nothing can be uploaded until you sign in.', needsSignIn: true };
    }
    return { tone: 'ok', label: 'Signed in', text: 'This computer uploads its time to your account.', needsSignIn: false };
  });
  const signin = $derived(status ? readSignin(status.signin) : null);

  const verification = (v: string | null) =>
    v === 'verified' ? 'Verified' : v === 'pending' ? 'Verification pending' : v === 'needs_submission' ? 'Not verified yet' : v === 'ineligible' ? 'Not eligible' : (v ?? 'Not reported');
</script>

<SettingsSection id="account" title="Account and server">
  {#snippet actions()}
    {#if account}<span class="set-status"><i class={account.tone} aria-hidden="true"></i>{account.label}</span>{/if}
  {/snippet}

  {#if !status}
    <div aria-busy={daemon.phase === 'loading'}>
      {#if daemon.phase === 'unknown'}
        <ErrorState compact title="The app cannot read the tracker" message={daemon.detail} onretry={() => void daemon.refresh()} />
      {:else}
        <span class="sr-only" role="status">Checking the tracker</span>
        <Skeleton lines={3} />
      {/if}
    </div>
  {:else if account}
    <p class="set-text">{account.text}</p>
    {#if status.reachable}
      <dl class="set-tiles spaced">
        <div><dt>Username</dt><dd>{status.username ?? 'None'}</dd></div>
        <div><dt>Server</dt><dd class="mono selectable">{status.server ?? 'None'}</dd></div>
        <div>
          <dt>Last upload</dt>
          <dd>{status.local_only ? 'Not uploading' : status.last_upload ? formatAgo(status.last_upload) : 'No upload yet'}</dd>
        </div>
      </dl>
    {/if}

    {#if status.reachable && status.upload_error}
      <p class="set-alert" role="alert"><strong>The last upload failed.</strong> <span class="selectable">{status.upload_error}</span></p>
    {/if}
    {#if signin?.kind === 'waiting'}
      <p class="set-alert info" role="status">
        <strong>Waiting for you to finish signing in.</strong> Type <span class="mono selectable">{signin.code}</span> on the page that opened in your browser.
      </p>
    {:else if signin?.kind === 'failed'}
      <p class="set-alert" role="alert"><strong>Signing in failed.</strong> <span class="selectable">{signin.reason}</span></p>
    {:else if signin?.kind === 'unknown'}
      <p class="set-alert info" role="status">The tracker reported a sign-in state this version of the app does not recognize.</p>
    {/if}

    {#if account.needsSignIn}
      <div class="set-sub">
        <h3 class="set-h">How to sign in</h3>
        <SignInHelp buttons={false} />
      </div>
    {/if}
  {/if}
</SettingsSection>

<SettingsSection id="profile" title="Your profile on the server">
  {#if sample}<SampleNote what="The profile details below" />{/if}
  <div aria-busy={profile.state.status === 'loading'}>
    {#if profile.state.status === 'loading'}
      <span class="sr-only" role="status">Loading profile</span>
      <Skeleton lines={3} />
    {:else if profile.state.status === 'error'}
      <ErrorState
        compact
        title="Your profile could not be loaded"
        message="The server details did not arrive. The sign-in state above comes from the tracker and is not affected."
        detail={profile.state.message}
        onretry={() => void profile.load()}
      />
    {:else}
      {@const p = profile.state.data.profile}
      <dl class="set-tiles two" class:spaced={sample}>
        <div><dt>Display name</dt><dd>{p.display_name || 'None'}</dd></div>
        <div><dt>Public profile</dt><dd>{p.is_public ? 'Visible to others' : 'Private'}</dd></div>
        <div><dt>Time zone</dt><dd>{p.timezone}</dd></div>
        <div><dt>Verification</dt><dd>{verification(p.verification_status)}</dd></div>
      </dl>
    {/if}
  </div>
  <div class="set-actions">
    <Button size="sm" icon="external" onclick={() => void openWebsite('/app/settings/')}>Edit profile on the website</Button>
  </div>
</SettingsSection>

<style>
  /* Four values read better two by two. */
  .two {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
</style>
