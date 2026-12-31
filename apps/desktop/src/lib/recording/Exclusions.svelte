<script lang="ts">
  import { Button, IconButton, InfoButton } from '$lib/ui';
  import { recordingSources } from '$lib/ipc';
  import { recorder } from '$lib/stores/recorder.svelte';
  import { EXCLUSION_LIMITS, NOTIFICATION_WORDS } from './words';

  /** Which apps are never captured, and what that cannot promise. */
  const uid = $props.id();
  const settings = $derived(recorder.status?.settings);
  const apps = $derived(settings?.exclude_apps ?? []);
  const system = $derived(recorder.status?.system ?? 'windows');

  let name = $state('');
  let open = $state<string[]>([]);

  const isListed = (app: string) => apps.some((known) => known.toLowerCase() === app.toLowerCase());
  const offered = $derived(open.filter((app) => !isListed(app)));

  /** The apps with a window, so that nobody has to know what a program is called. Typing a name works without it. */
  async function lookUp() {
    try {
      const found = (await recordingSources()).flatMap((s) => (s.app ? [s.app] : []));
      open = [...new Set(found)].sort((a, b) => a.localeCompare(b));
    } catch {
      open = [];
    }
  }

  const change = (exclude_apps: string[]) => settings && recorder.set({ ...settings, exclude_apps });

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const app = name.trim();
    if (!app || isListed(app) || (await change([...apps, app]))) name = '';
  }
</script>

{#if settings && recorder.status?.supported}
  <section class="box" aria-labelledby="{uid}-h">
    <div class="head">
      <h2 id="{uid}-h">Never captured</h2>
      <InfoButton label="About what is never captured">
        {#each EXCLUSION_LIMITS[system] as limit (limit)}<p>{limit}</p>{/each}
      </InfoButton>
    </div>
    <p class="note">
      While one of these apps, or a private window of Edge or Firefox, has a window on the captured screen, no picture is taken until it is minimized or closed. {NOTIFICATION_WORDS[system]} Chrome and Brave do not say that a window is private: exclude the whole browser, or capture one window instead of a screen.
    </p>

    <ul>
      {#each apps as app (app)}
        <li>
          <span title={app}>{app}</span>
          <IconButton icon="close" size="sm" label="Capture {app} again" tooltip="Remove" disabled={recorder.busy} onclick={() => change(apps.filter((a) => a !== app))} />
        </li>
      {:else}
        <li class="none">No app is excluded.</li>
      {/each}
    </ul>

    <form onsubmit={add}>
      <label for="{uid}-app">App to exclude</label>
      <div class="row">
        <input id="{uid}-app" list="{uid}-open" maxlength="100" autocomplete="off" spellcheck="false" placeholder="Name of the program, like Discord" bind:value={name} onfocus={lookUp} />
        <datalist id="{uid}-open">{#each offered as app (app)}<option value={app}></option>{/each}</datalist>
        <Button type="submit" disabled={recorder.busy || !name.trim()}>Exclude</Button>
      </div>
    </form>
    <p class="note">This applies from now on. Delete the buffer to remove what is already in it.</p>
  </section>
{/if}

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--s-1);
  }
  h2 {
    font-size: var(--text-card);
  }
  .note {
    font-size: 13px;
    color: var(--muted);
    text-wrap: pretty;
  }
  ul {
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 2px;
    max-width: 100%;
    padding: 2px 2px 2px 10px;
    border-radius: var(--r-control);
    background: var(--well);
    font-size: 13px;
  }
  li span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    padding: 6px 10px;
    color: var(--muted);
  }
  label {
    display: block;
    margin-bottom: var(--s-1);
    font-size: 13px;
    font-weight: 600;
  }
  .row {
    display: flex;
    gap: var(--s-2);
  }
  input {
    flex: 1;
    min-width: 0;
    height: var(--control-h);
    padding: 0 var(--s-3);
    background: var(--control-bg);
    border: 1px solid var(--control-line);
    border-radius: var(--r-control);
    font-size: var(--text-md);
    color: var(--ink);
  }
</style>
