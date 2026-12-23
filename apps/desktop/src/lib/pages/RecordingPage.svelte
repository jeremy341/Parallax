<script lang="ts">
  import { InfoButton, PageHeader } from '$lib/ui';
  import { CONTROLS, NEVER, PLAN_STEPS } from './recording-plan';
  import MoreButton from './MoreButton.svelte';
  import ReviewWillShow from './recording/ReviewWillShow.svelte';

  /** What exists in the project for each step, opened for the whole list at once. */
  let showToday = $state(false);
</script>

<svelte:head><title>Recording (TBA) · Parallax</title></svelte:head>

<div class="page narrow">
  <PageHeader title="Recording" badge="TBA" />

  <section class="status" aria-labelledby="status-h">
    <h2 id="status-h" class="sr-only">Status</h2>
    <p class="state"><i aria-hidden="true"></i>TBA — no capture code exists yet. There is nothing here to switch on.</p>
    <p class="big">
      Recording is not available yet. When it arrives it will only be used to back up time you submit, never for private analysis.
    </p>
    <p class="body">
      Nothing is recorded without your explicit consent, and you will see and cut what is shared before anyone else does. Personal analytics, which is every other page in this app, works without recording.
    </p>
  </section>

  <div class="box two">
    <section aria-labelledby="ctl-h">
      <h2 id="ctl-h">What you will control</h2>
      <ul class="list">
        {#each CONTROLS as c (c)}<li>{c}</li>{/each}
      </ul>
    </section>
    <section aria-labelledby="nvr-h">
      <h2 id="nvr-h">What will never happen</h2>
      <ul class="list">
        {#each NEVER as n (n)}<li>{n}</li>{/each}
      </ul>
    </section>
  </div>

  <section aria-labelledby="chain-h" class="sec box">
    <div class="head">
      <h2 id="chain-h">The plan, step by step</h2>
      <InfoButton label="About The plan" text={['Each step builds on the one before. “Today” says what exists in the project now.']} />
      <p class="sub">All planned. None of these steps is built for recording.</p>
    </div>

    <ol class="chain">
      {#each PLAN_STEPS as step, i (step.code)}
        <li>
          <span class="n num" aria-hidden="true">{i + 1}</span>
          <div class="step">
            <div class="step-head">
              <h3>{step.title}</h3>
              <span class="code mono">{step.code}</span>
            </div>
            <p class="what">{step.what}</p>
            {#if showToday}<p class="today"><span class="tag">Today</span> {step.today}</p>{/if}
          </div>
        </li>
      {/each}
    </ol>

    <MoreButton open={showToday} more="Show what exists today" less="Hide what exists today" onclick={() => (showToday = !showToday)} />
  </section>

  <ReviewWillShow />

  <p class="foot">
    This is the plan as written on 15 December 2026, and it can still change. No date is promised. This page will describe recording as it really is once something exists.
  </p>
</div>

<style>
  .narrow {
    max-width: 760px;
    gap: var(--s-4);
  }
  .status {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-bottom: var(--s-2);
  }
  .state {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .state i {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
  }
  .big {
    font-size: 20px;
    font-weight: 500;
    line-height: 1.4;
    letter-spacing: -0.01em;
    max-width: 44ch;
    text-wrap: pretty;
  }
  .body {
    color: var(--muted);
    max-width: 62ch;
  }
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-5);
  }
  .sec {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  h2 {
    font-family: var(--font);
    font-size: var(--text-card);
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 2px var(--s-3);
  }
  .sub {
    flex-basis: 100%;
    font-size: 13px;
    color: var(--muted);
  }
  .list {
    list-style: none;
    margin: var(--s-3) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    color: var(--muted);
    font-size: 14px;
  }
  .chain {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .chain li {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    gap: var(--s-3);
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  .chain li:first-child {
    border-top: 0;
    padding-top: 0;
  }
  .n {
    font-size: 14px;
    color: var(--muted);
    padding-top: 1px;
  }
  .step {
    min-width: 0;
  }
  .step-head {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: var(--s-1) var(--s-3);
  }
  h3 {
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
  }
  .code {
    color: var(--muted);
    font-size: 12px;
  }
  .what {
    margin-top: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .today {
    margin-top: 6px;
    font-size: 13px;
    color: var(--muted);
  }
  .tag {
    margin-right: 6px;
    font-weight: 600;
    color: var(--ink);
  }
  .foot {
    font-size: 13px;
    color: var(--muted);
    max-width: 78ch;
  }
  @media (max-width: 820px) {
    .two {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
