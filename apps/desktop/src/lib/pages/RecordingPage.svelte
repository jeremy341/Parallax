<script lang="ts">
  import { Icon, InfoButton, PageHeader } from '$lib/ui';
  import ChecksSection from '$lib/proof/ChecksSection.svelte';
  import BufferSettings from '$lib/recording/BufferSettings.svelte';
  import Exclusions from '$lib/recording/Exclusions.svelte';
  import RecorderPanel from '$lib/recording/RecorderPanel.svelte';
  import Recordings from '$lib/recording/Recordings.svelte';
  import { CONTROLS, NEVER, PLAN_STEPS } from './recording-plan';
  import MoreButton from './MoreButton.svelte';
  import ReviewWillShow from './recording/ReviewWillShow.svelte';

  let showPlan = $state(false);
</script>

<svelte:head><title>Recording · Parallax</title></svelte:head>

<div class="page">
  <PageHeader title="Recording" description="The last minutes of one screen or window as a timelapse, kept on this computer." />

  <RecorderPanel />
  <ChecksSection />
  <Recordings />

  <div class="pair">
    <BufferSettings />
    <Exclusions />
  </div>

  <div class="pair">
    <section class="box" aria-labelledby="ctl-h">
      <h2 id="ctl-h">What you control</h2>
      <ul class="list">
        {#each CONTROLS as c (c)}<li><Icon name="check" size={15} />{c}</li>{/each}
      </ul>
    </section>
    <section class="box" aria-labelledby="nvr-h">
      <h2 id="nvr-h">What it does not do</h2>
      <ul class="list">
        {#each NEVER as n (n)}<li><Icon name="close" size={15} />{n}</li>{/each}
      </ul>
    </section>
  </div>

  <div>
    <MoreButton open={showPlan} more="Show the plan for submitting recordings" less="Hide the plan" onclick={() => (showPlan = !showPlan)} />
  </div>

  {#if showPlan}
    <section aria-labelledby="chain-h" class="sec box">
      <div class="head">
        <h2 id="chain-h">The plan, step by step</h2>
        <InfoButton label="About The plan" text={['Each step builds on the one before. “Today” says what exists in the project now.']} />
        <p class="sub">Recordings are meant to back up time you submit. Only the first part of capture and picture checks are built. No date is promised.</p>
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
              <p class="today"><span class="tag">Today</span> {step.today}</p>
            </div>
          </li>
        {/each}
      </ol>
    </section>

    <ReviewWillShow />
  {/if}
</div>

<style>
  .page {
    gap: var(--s-3);
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-3);
  }
  .pair > :global(:only-child) {
    grid-column: 1 / -1;
  }
  /* Neither card is shown where the recorder cannot run. */
  .pair:not(:has(*)) {
    display: none;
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
    margin: 0;
    padding: 0;
    color: var(--muted);
    font-size: var(--text-md);
  }
  .list li {
    display: flex;
    gap: var(--s-3);
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  .list li:first-child {
    border-top: 0;
    padding-top: 0;
  }
  .list li :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--ink);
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
  @media (max-width: 1060px) {
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
