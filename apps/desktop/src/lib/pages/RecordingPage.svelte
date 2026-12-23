<script lang="ts">
  import { PageHeader } from '$lib/ui';
  import { CONTROLS, NEVER, PLAN_STEPS } from './recording-plan';
  import ReviewWillShow from './recording/ReviewWillShow.svelte';
</script>

<svelte:head><title>Recording (TBA) · Parallax</title></svelte:head>

<div class="page narrow">
  <PageHeader
    title="Recording"
    badge="TBA"
    description="An explanation of something that does not exist yet. There is nothing here to switch on."
  />

  <section class="status" aria-labelledby="status-h">
    <h2 id="status-h" class="sr-only">Status</h2>
    <p class="state"><i aria-hidden="true"></i>TBA — no capture code exists yet</p>
    <p class="big">
      Recording is not available yet. When it arrives it will only be used to back up time you submit, never for private analysis.
    </p>
    <p class="body">
      Nothing is recorded without your explicit consent, and you will see and cut what is shared before anyone else does. Personal analytics, which is every other page in this app, works without recording.
    </p>
  </section>

  <section aria-labelledby="chain-h" class="sec box">
    <div class="sec-head">
      <h2 id="chain-h">The plan, step by step</h2>
      <p class="sub">
        Each step builds on the one before. None of them is built for recording. “Today” says what exists in the project now.
      </p>
    </div>

    <ol class="chain">
      {#each PLAN_STEPS as step, i (step.code)}
        <li>
          <span class="n num" aria-hidden="true">{i + 1}</span>
          <div class="step">
            <div class="step-head">
              <h3>{step.title}</h3>
              <span class="code mono">{step.code}</span>
              <span class="planned">Planned</span>
            </div>
            <p class="what">{step.what}</p>
            <p class="today"><span class="tag">Today</span> {step.today}</p>
          </div>
        </li>
      {/each}
    </ol>
  </section>

  <ReviewWillShow />

  <div class="two">
    <section class="sec box" aria-labelledby="ctl-h">
      <h2 id="ctl-h">What you will control</h2>
      <ul class="list">
        {#each CONTROLS as c (c)}<li>{c}</li>{/each}
      </ul>
    </section>
    <section class="sec box" aria-labelledby="nvr-h">
      <h2 id="nvr-h">What will never happen</h2>
      <ul class="list">
        {#each NEVER as n (n)}<li>{n}</li>{/each}
      </ul>
    </section>
  </div>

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
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .state i {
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
  .sub {
    font-size: 13px;
    color: var(--muted);
    margin-top: 2px;
    max-width: 62ch;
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
    padding: var(--s-4) 0;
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
  .planned {
    margin-left: auto;
    font-size: 13px;
    color: var(--muted);
  }
  .what {
    margin-top: 4px;
    color: var(--ink);
    max-width: 62ch;
  }
  .today {
    margin-top: 6px;
    font-size: 13px;
    color: var(--muted);
    max-width: 62ch;
  }
  .tag {
    margin-right: 6px;
    font-weight: 600;
    color: var(--ink);
  }
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-4);
    align-items: stretch;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    color: var(--muted);
    font-size: 14px;
  }
  .list li {
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  .list li:first-child {
    border-top: 0;
    padding-top: 0;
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
