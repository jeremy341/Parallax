<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { Button, ErrorState, Pill, Toggle } from '$lib/ui';
  import { SIGN_IN_HREF } from '$lib/shell/nav';
  import { proof } from '$lib/stores/proof.svelte';
  import { plural } from '$lib/recording/words';
  import SendPanel from './SendPanel.svelte';
  import { askedWords, dayWords, STATUS_TONES, STATUS_WORDS } from './words';

  let picked = $state<number | null>(null);

  const checks = $derived(proof.checks);
  const sendingId = $derived(proof.sending && !proof.sending.done ? proof.sending.id : null);
  const shown = $derived(checks?.requests.find((r) => r.id === (sendingId ?? picked) && r.status === 'open'));

  onMount(() => void proof.refresh());

  // The Windows notification opens the page here. The section is only there once the server has answered.
  let section: HTMLElement | undefined = $state();
  $effect(() => {
    if (section && page.url.hash === '#checks') section.scrollIntoView();
  });
</script>

{#if shown}
  {#key shown.id}<SendPanel request={shown} onclose={() => (picked = null)} />{/key}
{/if}

{#if checks ? checks.state !== 'unsupported' : proof.error}
  <section id="checks" class="box" aria-labelledby="checks-h" bind:this={section}>
    <h2 id="checks-h">Picture checks</h2>

    {#if proof.error}
      <ErrorState compact message={proof.error} onretry={proof.refresh} />
    {/if}

    {#if checks?.state === 'signed_out'}
      <p class="note">Picture checks need an account. <a href={SIGN_IN_HREF}>Sign in</a> to use them.</p>
    {:else if checks}
      <Toggle label="Take part in picture checks" description={checks.on ? 'Turning them off stops new requests.' : 'Off until you turn them on.'} checked={checks.on} disabled={proof.busy} onchange={proof.set} />
      <dl>
        <div>
          <dt>What is asked</dt>
          <dd>Pictures of short stretches of your counted time, at most 30 minutes each: stretches the server's rules flag, and some picked at random.</dd>
        </div>
        <div>
          <dt>What leaves</dt>
          <dd>Nothing until you send it. You look at the pictures first and can cut time or cover areas. Only minutes you recorded can be sent.</dd>
        </div>
        <div>
          <dt>Who sees it</dt>
          <dd>Parallax staff. A program you let review your work can also fetch the ones taken while you worked on a project you haven't hidden, now or later (also one you connect afterwards), and can keep copies, also after you disconnect it. Pictures on the server are deleted 30 days after review, or 60 days after sending if nobody reviews them.</dd>
        </div>
        <div>
          <dt>If you do not send</dt>
          <dd>Nothing changes by itself. Parallax staff see it was not sent.</dd>
        </div>
      </dl>

      {#if checks.requests.length}
        <ul>
          {#each checks.requests as r (r.id)}
            <li>
              <div class="what">
                <h3>{askedWords(r)}</h3>
                <Pill tone={STATUS_TONES[r.status]} size="sm">{STATUS_WORDS[r.status]}</Pill>
                <p>Asked because of {r.why}.</p>
                {#if r.status === 'open'}
                  <p>Send by {dayWords(r.due_ms)}.{proof.aside.includes(r.id) ? ' You chose not to send.' : ''}</p>
                  {#if r.pictures && sendingId !== r.id}
                    <p>{plural(r.pictures, 'picture')} on the server, not handed over. Nobody can see them.</p>
                  {/if}
                {/if}
                {#if r.note}<p class="said">Staff: {r.note}</p>{/if}
              </div>
              <div class="acts">
                {#if r.status === 'open'}
                  <Button size="sm" variant={shown?.id === r.id ? 'ghost' : 'secondary'} disabled={sendingId !== null} onclick={() => (picked = r.id)}>
                    Look at pictures<span class="sr-only"> for {askedWords(r)}</span>
                  </Button>
                {/if}
                {#if r.status === 'sent' || (r.status === 'open' && r.pictures && sendingId !== r.id)}
                  <Button size="sm" disabled={proof.busy} onclick={() => proof.withdraw(r.id)}>
                    {r.status === 'sent' ? 'Take back' : 'Remove them'}<span class="sr-only">, {askedWords(r)}</span>
                  </Button>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {:else if checks.on}
        <p class="note">No requests. A new one shows here, with a notice.</p>
      {/if}
      {#if !checks.on && checks.requests.some((r) => r.status === 'open')}
        <p class="note">Picture checks are off, so nothing new is asked. Open requests stay until their date.</p>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  h2 {
    font-size: var(--text-card);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-2);
    margin: 0;
    font-size: 13px;
  }
  dl div {
    padding: var(--s-3) var(--s-4);
    border-radius: var(--r-control);
    background: var(--well);
  }
  dt {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  dd {
    margin: 2px 0 0;
  }
  @media (max-width: 860px) {
    dl {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-3);
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  .what {
    flex: 1;
    min-width: 220px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .what p {
    font-size: 13px;
    color: var(--muted);
  }
  .what .said {
    color: var(--ink);
  }
  .acts {
    display: flex;
    gap: var(--s-2);
  }
  .note {
    font-size: 13px;
    color: var(--muted);
  }
</style>
