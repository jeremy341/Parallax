<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { tick } from 'svelte';
  import { Button, Icon } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { readSignin, setMockState } from '$lib/ipc';
  import { AGENT_APPS } from '$lib/pages/agent-apps';
  import SignInHelp from '$lib/pages/SignInHelp.svelte';
  import { WELCOME_DONE_KEY } from '$lib/shell/nav';
  import { PrivacyChoices } from '$lib/privacy';
  import StatusDot from '$lib/shell/StatusDot.svelte';

  const STEPS = [
    { id: 'signin', title: 'Sign in', short: 'Sign in' },
    { id: 'tools', title: 'Connect tools', short: 'Tools' },
    { id: 'privacy', title: 'Choose privacy', short: 'Privacy' },
    { id: 'counts', title: 'What counts', short: 'What counts' }
  ] as const;

  const STEP_KEY = 'parallax.welcome.step';
  const reauth = page.url.searchParams.get('reauth') === '1';

  /** Progress survives a reload for this window session. A re-sign-in always starts at the first step. */
  function savedStep(): number {
    if (reauth) return 0;
    try {
      const n = Number(sessionStorage.getItem(STEP_KEY));
      if (Number.isInteger(n) && n >= 0 && n < STEPS.length) return n;
    } catch {
      /* storage unavailable: start at the beginning */
    }
    return 0;
  }

  let step = $state(savedStep());
  let heading: HTMLHeadingElement | undefined = $state();

  $effect(() => {
    const value = String(step);
    try {
      sessionStorage.setItem(STEP_KEY, value);
    } catch {
      /* not saved: a reload simply starts again */
    }
  });

  const s = $derived(daemon.status);
  const signin = $derived(readSignin(s?.signin));
  const signedIn = $derived(!!s?.username && !s.token_rejected);
  const localOnly = $derived(!!s?.reachable && s.local_only);

  async function go(to: number) {
    step = Math.min(Math.max(to, 0), STEPS.length - 1);
    await tick();
    heading?.focus();
  }

  function finish() {
    localStorage.setItem(WELCOME_DONE_KEY, '1');
    try {
      sessionStorage.removeItem(STEP_KEY);
    } catch {
      /* nothing to clear */
    }
    void goto('/today');
  }

  const isLast = $derived(step === STEPS.length - 1);

  // Signing in again is one screen, not the whole first run.
  function backToAccount() {
    void goto('/settings?tab=account');
  }
</script>

<svelte:head><title>Welcome to Parallax</title></svelte:head>

<div class="welcome">
  {#if !reauth}
    <ol class="dots" aria-label="Setup steps">
      {#each STEPS as st, i (st.id)}
        <li>
          <button type="button" class:on={i === step} class:done={i < step} aria-current={i === step ? 'step' : undefined} onclick={() => go(i)}>
            <span class="sr-only">Step {i + 1} of {STEPS.length}: {st.short}</span>
          </button>
        </li>
      {/each}
    </ol>
  {/if}

  <section class="step" aria-labelledby="stepTitle">
    <header class="head">
      <p class="eyebrow">{reauth ? 'Sign in again' : `Step ${step + 1} of ${STEPS.length}`}</p>
      <h1 id="stepTitle" tabindex="-1" bind:this={heading}>{STEPS[step].title}</h1>
    </header>

    {#if step === 0}
      <p class="lead">
        {reauth
          ? 'This computer needs to be signed in again before it can upload time.'
          : 'Your account is where your counted time is added up and reviewed. The tracker on this computer uploads to it once you are signed in.'}
      </p>

      {#if daemon.phase === 'loading'}
        <div class="row" role="status"><StatusDot tone="neutral" /><div><strong>Checking the tracker.</strong></div></div>
      {:else if !s?.reachable}
        <div class="row" role="alert">
          <StatusDot tone="danger" />
          <div>
            <strong>{daemon.headline}.</strong>
            <div class="sub">{daemon.detail}</div>
            {#if daemon.phase === 'down'}
              <div class="act"><Button size="sm" loading={daemon.busy} onclick={() => daemon.startTracker()}>Start tracker</Button></div>
            {/if}
          </div>
        </div>
      {:else if localOnly}
        <div class="row" role="status">
          <StatusDot tone="neutral" />
          <div>
            <strong>Local mode.</strong>
            <div class="sub">The tracker was started with <span class="mono">--local</span>. Nothing is uploaded and there is no account.</div>
          </div>
        </div>
      {:else if signin.kind === 'waiting'}
        <div class="code" role="status">
          <div class="sub">Pairing code from the tracker</div>
          <div class="c mono selectable">{signin.code}</div>
          <div class="sub">Waiting for you to approve this code in your account.</div>
        </div>
      {:else if signedIn}
        <div class="row" role="status">
          <StatusDot tone="ok" />
          <div>
            <strong>Signed in as <span class="mono">{s?.username}</span></strong>
            {#if s?.server}<div class="sub mono">{s.server}</div>{/if}
          </div>
        </div>
      {:else}
        {#if s?.token_rejected}
          <div class="row" role="alert">
            <StatusDot tone="danger" />
            <div><strong>The server rejected this computer.</strong><div class="sub">Its earlier sign-in is no longer valid.</div></div>
          </div>
        {:else if signin.kind === 'failed'}
          <div class="row" role="alert">
            <StatusDot tone="danger" />
            <div><strong>Sign-in failed.</strong><div class="sub selectable">{signin.reason}</div></div>
          </div>
        {:else}
          <div class="row" role="status">
            <StatusDot tone="neutral" />
            <div><strong>Not signed in.</strong><div class="sub">Nothing can be uploaded until you sign in.</div></div>
          </div>
        {/if}
        <SignInHelp />
        {#if daemon.mock}
          <p class="hint">
            <Icon name="info" size={14} />
            <span>
              This browser preview has no real tracker.
              <button type="button" class="linkish" onclick={() => { setMockState('ok'); void daemon.refresh(); }}>Pretend sign-in worked</button>
            </span>
          </p>
        {/if}
      {/if}
    {:else if step === 1}
      <p class="lead">There is nothing to connect from this app. This is what the tracker reads.</p>

      <div class="tools">
        <h2>Editors and terminals</h2>
        <p>
          Keyboard and mouse input in a recognized editor or terminal counts without any plugin. Editor plugins that send
          WakaTime-compatible heartbeats are set up by the Parallax installer.
        </p>

        <h2>Agent apps</h2>
        <p>The tracker reads the local logs of these on its own when they are on this computer. It does not in local mode.</p>
        <p class="names">{AGENT_APPS.join(' · ')}</p>

        <h2>Git</h2>
        <p>Saves and commits in the git projects you work in are noted, with paths relative to the project.</p>
      </div>

      <p class="hint">
        <Icon name="info" size={14} />
        <span>
          The app cannot show what the tracker found on this computer. <span class="mono selectable">parallax doctor</span>
          in a terminal reports on the Claude Code, Codex and OpenCode folders and the editor heartbeat route. A reader
          does not mean every version of a tool has been tried.
        </span>
      </p>
    {:else if step === 2}
      <p class="lead">What you can limit today, and how.</p>
      <PrivacyChoices />
    {:else}
      <p class="lead">What the numbers mean, in plain terms.</p>
      <div class="legend">
        <div class="lg"><i class="sw counted"></i><div><strong>Counted time</strong><div class="sub">Time the counting rule credits to you. It is the number that is added up and reviewed.</div></div></div>
        <div class="lg"><i class="sw you"></i><div><strong>Your input</strong><div class="sub">Whether a second had keyboard or mouse input, never which keys. It is one of the signals counted time uses.</div></div></div>
        <div class="lg"><i class="sw agent"></i><div><strong>Agent runtime</strong><div class="sub">How long an agent app was working. It is shown next to your counted time and is never added to it.</div></div></div>
      </div>
      <div class="cant">
        <h2>What is counted</h2>
        <ul>
          <li>Seconds with input while an editor, terminal, testing window, agent app or documentation window is in front. Each second once.</li>
          <li>Editor heartbeats from coding by hand.</li>
          <li>Short gaps, and capped reading or thinking estimates, where there is evidence. These are estimates, not measurements.</li>
        </ul>
      </div>
      <div class="cant">
        <h2>What is not counted</h2>
        <ul>
          <li>An agent running, writing or replying on its own.</li>
          <li>Time while paused or off, and anything in an excluded folder.</li>
          <li>Unrecognized windows, and time with no input data. Real work can be missed here, such as reading without touching anything.</li>
        </ul>
      </div>
      <div class="cant">
        <h2>What Parallax cannot tell</h2>
        <ul>
          <li>Whether time was well spent, or whether you were paying attention.</li>
          <li>Anything on a computer it is not running on.</li>
          <li>What is on your screen. It does not record it. Recording is planned, not built, and would need your consent.</li>
        </ul>
      </div>
      <p class="hint">
        <Icon name="info" size={14} />
        <span>The tracker runs on its own. It may already be counting before you finish these steps, and it goes on after you close this window.</span>
      </p>
    {/if}

    <footer class="foot">
      {#if reauth}
        <Button variant="primary" onclick={backToAccount}>Done</Button>
      {:else}
        {#if isLast}
          <Button variant="primary" iconEnd="arrow-right" onclick={finish}>Open Parallax</Button>
        {:else}
          <Button variant="primary" iconEnd="arrow-right" onclick={() => go(step + 1)}>
            {step === 0 && !signedIn && !localOnly ? 'Continue without signing in' : 'Continue'}
          </Button>
        {/if}
        <Button variant="ghost" disabled={step === 0} onclick={() => go(step - 1)}>Back</Button>
      {/if}
    </footer>
  </section>
</div>

<style>
  .welcome {
    max-width: 560px;
    margin: 0 auto;
    padding: var(--s-5) var(--s-5) var(--s-7);
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
  }
  .dots {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    justify-content: center;
    gap: 4px;
  }
  /* The dot is 8 px; the button around it is a 24 px target. */
  .dots button {
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    background: transparent;
    display: grid;
    place-items: center;
    border-radius: 50%;
  }
  .dots button::before {
    content: '';
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--line-strong);
    transition: background-color var(--m-in) var(--ease);
  }
  .dots button.done::before {
    background: var(--muted);
  }
  .dots button.on::before {
    background: var(--ink);
  }
  .step {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    min-width: 0;
  }
  .head {
    display: grid;
    justify-items: center;
    gap: var(--s-2);
    text-align: center;
  }
  .eyebrow {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  h1 {
    margin: 0;
    font-size: 40px;
    font-weight: 600;
    line-height: 1.08;
    letter-spacing: -0.035em;
    text-wrap: balance;
  }
  h1:focus {
    outline: none;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }
  .lead {
    margin: 0;
    text-align: center;
    text-wrap: balance;
    color: var(--muted);
    font-size: 16px;
    line-height: 1.5;
  }
  .sub {
    color: var(--muted);
    font-size: 13px;
    font-weight: 400;
    margin-top: 2px;
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    gap: var(--s-3);
    align-items: flex-start;
    padding: var(--s-4);
    background: var(--surface);
    border-radius: var(--r-card);
    font-size: 14px;
  }
  .row :global(.dot) {
    margin-top: 6px;
  }
  .row strong {
    font-weight: 600;
  }
  .code {
    padding: var(--s-4);
    background: var(--surface);
    border-radius: var(--r-card);
    text-align: center;
  }
  .code .c {
    font-size: 28px;
    letter-spacing: 0.12em;
    margin: var(--s-2) 0;
  }
  .act {
    margin-top: var(--s-3);
  }
  .hint {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .hint :global(svg) {
    margin-top: 2px;
    flex: none;
  }
  .linkish {
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .tools {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .tools h2:not(:first-child) {
    margin-top: var(--s-3);
  }
  .tools p {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .tools .names {
    color: var(--ink);
    font-size: 14px;
  }
  .legend {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .lg {
    display: flex;
    gap: var(--s-3);
    align-items: flex-start;
    font-size: 14px;
  }
  .lg strong {
    font-weight: 600;
  }
  .sw {
    flex: none;
    width: 14px;
    height: 14px;
    margin-top: 3px;
    border-radius: 6px;
  }
  .sw.counted {
    background: var(--accent);
  }
  .sw.you {
    background: var(--ink);
  }
  .sw.agent {
    background: repeating-linear-gradient(135deg, var(--hatch) 0 2px, var(--faint) 2px 5px);
  }
  .cant {
    padding: var(--s-4) var(--s-5);
    background: var(--surface);
    border-radius: var(--r-card);
  }
  .cant h2 {
    margin-bottom: var(--s-3);
  }
  .cant ul {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    color: var(--muted);
    font-size: 13px;
    list-style: disc;
  }
  .foot {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-2);
    margin-top: var(--s-2);
  }
  .foot :global(.btn:first-child) {
    min-width: 240px;
  }
  @media (max-width: 480px) {
    h1 {
      font-size: 32px;
    }
  }
  @media (forced-colors: active) {
    .dots button.on::before {
      background: Highlight;
    }
  }
</style>
