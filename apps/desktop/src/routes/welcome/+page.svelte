<script lang="ts">
  import { goto, onNavigate } from '$app/navigation';
  import { page } from '$app/state';
  import { onMount, tick } from 'svelte';
  import { Button, Icon } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { readSignin, setMockState } from '$lib/ipc';
  import { AGENT_APPS } from '$lib/pages/agent-apps';
  import SignInHelp from '$lib/pages/SignInHelp.svelte';
  import { WELCOME_DONE_KEY } from '$lib/shell/nav';
  import { PrivacyChoices } from '$lib/privacy';
  import StatusDot from '$lib/shell/StatusDot.svelte';
  import { theme } from '$lib/theme.svelte';
  import { mountStage, type FieldName, type Stage, type StagePose } from '$lib/signup/stage';
  import './welcome.css';

  const STEPS = [
    { id: 'signin', title: 'Sign in.', short: 'Sign in' },
    { id: 'tools', title: 'Nothing to connect.', short: 'Tools' },
    { id: 'privacy', title: 'You hold the switch.', short: 'Privacy' },
    { id: 'counts', title: 'What counts.', short: 'What counts' }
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
  const waiting = $derived(!!s?.reachable && !localOnly && signin.kind === 'waiting');

  const stepId = $derived(STEPS[step].id);
  const connected = $derived(stepId === 'signin' && !!s?.reachable && !localOnly && !waiting && signedIn);
  const title = $derived(connected ? 'You’re in.' : STEPS[step].title);

  // ---- The stage: one field per step, and the mark travelling between them. --------------------------------------

  const field = $derived<FieldName>(
    stepId === 'tools' ? 'ink' : stepId === 'privacy' ? (theme.resolved === 'dark' ? 'night' : 'light') : 'orange'
  );

  /** Pointing at the last button brings the two views together. */
  let aiming = $state(false);

  const FLAT: StagePose = { leanX: 0, leanY: 0 };
  const pose = $derived.by<StagePose>(() => {
    if (stepId === 'tools') return { leanX: -0.6, leanY: 1.4 };
    if (stepId === 'privacy') return { leanX: -0.6, leanY: -1.2 };
    if (stepId === 'counts') return aiming ? FLAT : { leanX: 0.4, leanY: 1.5 };
    if (localOnly || (signedIn && !waiting)) return FLAT;
    return { leanX: 0.4, leanY: 1.5 };
  });

  let canvas: HTMLCanvasElement | undefined = $state();
  let slot: HTMLDivElement | undefined = $state();
  let stage = $state.raw<Stage>();
  /** Where the next field colour spreads from: the button that was pressed. */
  let origin: { x: number; y: number } | null = null;

  onMount(() => {
    const host = canvas!.closest<HTMLElement>('.frame') ?? canvas!.parentElement!;
    stage = mountStage(host, { canvas: canvas!, slot, field, ...pose });
    return () => stage?.destroy();
  });

  $effect(() => {
    stage?.set({ field, ...pose, origin });
  });
  // The rows slide apart for a moment whenever the mark is sent to another step.
  let shown: number | null = null;
  $effect(() => {
    if (!stage) return;
    if (shown !== null && step !== shown) stage.set({ travel: true });
    shown = step;
  });
  $effect(() => {
    stage?.set({ pulse: stepId === 'signin' && waiting });
  });

  // Celebrate a sign-in that happens while this screen is open, not one that was already there.
  let wasSignedIn: boolean | null = null;
  $effect(() => {
    if (!stage || !s) return;
    if (wasSignedIn === false && connected) stage.celebrate();
    wasSignedIn = signedIn;
  });

  function from(e?: MouseEvent) {
    const box = (e?.currentTarget as Element | undefined)?.getBoundingClientRect();
    origin = box ? { x: box.left + box.width / 2, y: box.top + box.height / 2 } : null;
  }

  async function go(to: number, e?: MouseEvent) {
    from(e);
    aiming = false;
    step = Math.min(Math.max(to, 0), STEPS.length - 1);
    await tick();
    heading?.focus({ preventScroll: true });
  }

  // Leaving the first run: the app opens out of the button that was pressed, where the webview can do that.
  let leaving = false;
  onNavigate((navigation) => {
    if (!leaving || !document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const root = document.documentElement;
    root.style.setProperty('--signup-x', `${origin?.x ?? innerWidth / 2}px`);
    root.style.setProperty('--signup-y', `${origin?.y ?? innerHeight / 2}px`);
    root.classList.add('signup-leaving');
    return new Promise((resolve) => {
      const transition = document.startViewTransition(async () => {
        resolve();
        await navigation.complete;
      });
      void transition.finished.finally(() => root.classList.remove('signup-leaving'));
    });
  });

  function finish(e?: MouseEvent) {
    from(e);
    leaving = true;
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

  const lead = $derived.by(() => {
    if (stepId === 'tools') return 'The tracker reads these on its own.';
    if (stepId === 'privacy') return 'What you can limit today.';
    if (stepId === 'counts') return 'Your time and your agent’s, side by side. Never added.';
    if (reauth && !connected) return 'This computer needs to be signed in again before it can upload time.';
    if (connected) return 'This computer uploads to your account now.';
    if (localOnly) return 'Everything stays on this computer.';
    return 'Your account adds up your counted time, and it is reviewed there.';
  });
</script>

<svelte:head><title>Welcome to Parallax</title></svelte:head>

<div class="welcome" data-step={stepId} data-field={field}>
  <canvas class="stage" aria-hidden="true" bind:this={canvas}></canvas>
  <div class="slot" aria-hidden="true" bind:this={slot}></div>

  <section class="step" aria-labelledby="stepTitle">
    {#key stepId}
      <div class="page">
        <header class="head">
          <p class="eyebrow rise" style="--i: 0">{reauth ? 'Sign in again' : `Step ${step + 1} of ${STEPS.length}`}</p>
          {#key title}
            <h1 id="stepTitle" tabindex="-1" bind:this={heading}>
              {#each title.split(' ') as word, i (i)}
                <span class="mask"><span class="word" style="--i: {i}">{word}</span></span>{' '}
              {/each}
            </h1>
          {/key}
          <p class="lead rise" style="--i: 2">{lead}</p>
        </header>

        {#if stepId === 'signin'}
          <div class="body rise" style="--i: 3">
            {#if daemon.phase === 'loading'}
              <div class="card paper status" role="status">
                <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
                <strong>Checking the tracker.</strong>
              </div>
            {:else if !s?.reachable}
              <div class="card paper status" role="alert">
                <StatusDot tone="danger" />
                <div>
                  <strong>{daemon.headline}.</strong>
                  <div class="sub">{daemon.detail}</div>
                  {#if daemon.phase === 'down'}
                    <div class="act"><Button size="sm" variant="primary" loading={daemon.busy} onclick={() => daemon.startTracker()}>Start tracker</Button></div>
                  {/if}
                </div>
              </div>
            {:else if localOnly}
              <div class="card paper status" role="status">
                <StatusDot tone="neutral" />
                <div>
                  <strong>Local mode.</strong>
                  <div class="sub">The tracker was started with <span class="mono">--local</span>. Nothing is uploaded and there is no account.</div>
                </div>
              </div>
            {:else if signin.kind === 'waiting'}
              <div class="card paper pairing" role="status">
                <div class="sub">Pairing code from the tracker</div>
                <p class="code mono selectable">
                  <span class="sr-only">{signin.code}</span>
                  <span aria-hidden="true">
                    {#each [...signin.code] as letter, i (i)}<span class:gap={letter === '-'} style="--i: {i}">{letter}</span>{/each}
                  </span>
                </p>
                <div class="waiting">
                  <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
                  Type this code on the page that opened in your browser, then approve it.
                </div>
              </div>
            {:else if signedIn}
              <div class="card paper done" role="status">
                <svg class="tick" viewBox="0 0 48 48" aria-hidden="true">
                  <rect width="48" height="48" rx="14" />
                  <path d="M13 25.5 21 33 36 16" pathLength="1" />
                </svg>
                <div>
                  <strong>Signed in as <span class="mono">{s?.username}</span></strong>
                  {#if s?.server}<div class="sub mono">{s.server}</div>{/if}
                </div>
              </div>
            {:else}
              <div class="card paper">
                {#if s?.token_rejected}
                  <div class="status flush" role="alert">
                    <StatusDot tone="danger" />
                    <div><strong>The server rejected this computer.</strong><div class="sub">Its earlier sign-in is no longer valid.</div></div>
                  </div>
                {:else if signin.kind === 'failed'}
                  <div class="status flush" role="alert">
                    <StatusDot tone="danger" />
                    <div><strong>Sign-in failed.</strong><div class="sub selectable">{signin.reason}</div></div>
                  </div>
                {:else}
                  <div class="status flush" role="status">
                    <StatusDot tone="neutral" />
                    <div><strong>Not signed in.</strong><div class="sub">Nothing can be uploaded until you sign in.</div></div>
                  </div>
                {/if}
                <SignInHelp commands />
              </div>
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
          </div>
        {:else if stepId === 'tools'}
          <div class="body">
            <div class="grid tools">
              <div class="card slate rise" style="--i: 3">
                <h2>Editors and terminals</h2>
                <p>Keyboard and mouse input in a recognized one counts without any plugin.</p>
              </div>
              <div class="card slate rise" style="--i: 4">
                <h2>Git</h2>
                <p>Saves and commits in your projects are noted, with paths relative to the project.</p>
              </div>
              <div class="card slate wide rise" style="--i: 5">
                <h2>Agent apps</h2>
                <p>Their local logs are read when they are on this computer. Not in local mode.</p>
                <ul class="names">
                  {#each AGENT_APPS as app, i (app)}<li style="--n: {i}">{app}</li>{/each}
                </ul>
              </div>
            </div>
            <details class="more rise" style="--i: 6">
              <summary>Plugins, and checking what was found</summary>
              <div>
                <p>Editor plugins that send WakaTime-compatible heartbeats are set up by the Parallax installer.</p>
                <p>
                  The app cannot show what the tracker found on this computer. <span class="mono selectable">parallax doctor</span>
                  in a terminal reports on the Claude Code, Codex and OpenCode folders and the editor heartbeat route. A reader
                  does not mean every version of a tool has been tried.
                </p>
              </div>
            </details>
          </div>
        {:else if stepId === 'privacy'}
          <div class="body choose rise" style="--i: 3">
            <PrivacyChoices />
          </div>
        {:else}
          <div class="body">
            <ul class="legend">
              <li class="card paper rise" style="--i: 3">
                <i class="sw counted" aria-hidden="true"></i>
                <strong>Counted time</strong>
                <span class="sub">What the counting rule credits to you. It is added up and reviewed.</span>
              </li>
              <li class="card paper rise" style="--i: 4">
                <i class="sw you" aria-hidden="true"></i>
                <strong>Your input</strong>
                <span class="sub">Whether a second had keyboard or mouse input, never which keys.</span>
              </li>
              <li class="card paper rise" style="--i: 5">
                <i class="sw agent" aria-hidden="true"></i>
                <strong>Agent runtime</strong>
                <span class="sub">How long an agent worked. Shown beside your time, never added.</span>
              </li>
            </ul>
            <div class="details rise" style="--i: 6">
              <details class="more">
                <summary>What is counted</summary>
                <ul>
                  <li>Time in an editor, terminal or testing window while you are at the computer. Each second once.</li>
                  <li>Prompts you type and agent replies you read, estimated from their word counts.</li>
                  <li>Short gaps between counted work. These are estimates too, not measurements.</li>
                  <li>Your input is one of the signals counted time uses.</li>
                </ul>
              </details>
              <details class="more">
                <summary>What is not counted</summary>
                <ul>
                  <li>An agent running, writing or replying on its own.</li>
                  <li>Time while paused or off, and anything in an excluded folder.</li>
                  <li>Unrecognized windows, and time with no input data. Real work can be missed here, such as reading without touching anything.</li>
                </ul>
              </details>
              <details class="more">
                <summary>What Parallax cannot tell</summary>
                <ul>
                  <li>Whether time was well spent, or whether you were paying attention.</li>
                  <li>Anything on a computer it is not running on.</li>
                  <li>What is on your screen. Tracking never looks at it. Recording the screen is separate, and only runs when you start it.</li>
                </ul>
              </details>
            </div>
            <p class="hint rise" style="--i: 7">
              <Icon name="info" size={14} />
              <span>The tracker runs on its own. It may already be counting before you finish these steps, and it goes on after you close this window.</span>
            </p>
          </div>
        {/if}
      </div>
    {/key}
  </section>

  <footer class="foot">
    <div class="actions">
      {#if reauth}
        <button type="button" class="go" onclick={backToAccount}>Done</button>
      {:else}
        {#if isLast}
          <button
            type="button"
            class="go"
            onclick={finish}
            onpointerenter={() => (aiming = true)}
            onpointerleave={() => (aiming = false)}
            onfocus={() => (aiming = true)}
            onblur={() => (aiming = false)}
          >
            Open Parallax <Icon name="arrow-right" size={18} />
          </button>
        {:else}
          <button type="button" class="go" class:quiet={step === 0 && !signedIn && !localOnly} onclick={(e) => go(step + 1, e)}>
            {step === 0 && !signedIn && !localOnly ? 'Continue without signing in' : 'Continue'}
            <Icon name="arrow-right" size={18} />
          </button>
        {/if}
        <button type="button" class="back" disabled={step === 0} onclick={(e) => go(step - 1, e)}>Back</button>
      {/if}
    </div>

    {#if !reauth}
      <ol class="steps" aria-label="Setup steps" style="--at: {step}">
        {#each STEPS as st, i (st.id)}
          <li>
            <button type="button" class:on={i === step} class:past={i < step} aria-current={i === step ? 'step' : undefined} onclick={(e) => go(i, e)}>
              <span class="sr-only">Step {i + 1} of {STEPS.length}: </span>{st.short}
            </button>
          </li>
        {/each}
      </ol>
    {/if}
  </footer>
</div>
