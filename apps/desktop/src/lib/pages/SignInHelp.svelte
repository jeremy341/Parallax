<script lang="ts">
  import { Button } from '$lib/ui';

  /**
   * The tracker's local API has no command that starts a sign-in, so these two buttons stay off and the real
   * routes are written out (tracker/crates/cli/src/account.rs, tray/menu.rs).
   *
   * `commands` is the first run's form: the same routes as two commands to copy, and no buttons that do nothing.
   */
  type Props = { buttons?: boolean; commands?: boolean };
  let { buttons = true, commands = false }: Props = $props();

  const ROUTES = [
    { command: 'parallax login', what: 'Signs in with your browser.' },
    { command: 'parallax login --code', what: 'A link and a code you can approve on any device.' }
  ];

  let copied = $state<string | null>(null);
  let failed = $state(false);
  let timer: ReturnType<typeof setTimeout>;

  async function copy(command: string) {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(command);
      copied = command;
      failed = false;
    } catch {
      copied = null;
      failed = true;
    }
    timer = setTimeout(() => (copied = null), 2000);
  }

  $effect(() => () => clearTimeout(timer));
</script>

{#if commands}
  <div class="help">
    <p><strong>The app can't start a sign-in yet.</strong> Run one of these in a terminal:</p>
    <ul class="routes">
      {#each ROUTES as route (route.command)}
        <li>
          <div class="cmd">
            <code class="selectable">{route.command}</code>
            <button type="button" aria-label="Copy {route.command}" onclick={() => copy(route.command)}>
              {copied === route.command ? 'Copied' : 'Copy'}
            </button>
          </div>
          <span>{route.what}</span>
        </li>
      {/each}
    </ul>
    <p>
      Or choose <strong>Sign in…</strong> in the menu of the tracker's own tray icon, separate from this app's. This app
      shows the result within about a minute.
    </p>
    <p class="sr-only" role="status">{copied ? `Copied ${copied}` : ''}</p>
    {#if failed}<p role="alert">Couldn't copy. Select the command instead.</p>{/if}
  </div>
{:else}
  <div class="help">
    {#if buttons}
      <div class="btns">
        <Button variant="primary" icon="browser" disabled>Connect in browser</Button>
        <Button icon="key" disabled>Pair a device</Button>
      </div>
    {/if}
    <p><strong>Not available in the app yet.</strong> Start the sign-in from the tracker instead, in one of these ways:</p>
    <ul>
      <li>The tracker has its own tray icon, separate from this app's. Choose <strong>Sign in…</strong> in its menu.</li>
      <li>Run <code class="selectable">parallax login</code> in a terminal to sign in with your browser.</li>
      <li>Run <code class="selectable">parallax login --code</code> to get a link and a code you can approve on any device.</li>
    </ul>
    <p>This app shows the result within about a minute.</p>
  </div>
{/if}

<style>
  .help {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    font-size: 13px;
    color: var(--muted);
  }
  .btns {
    display: flex;
    gap: var(--s-2);
    flex-wrap: wrap;
  }
  p {
    margin: 0;
  }
  strong {
    color: var(--ink);
    font-weight: 600;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    list-style: disc;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }
  code {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--ink);
  }

  .routes {
    padding: 0;
    list-style: none;
    gap: var(--s-3);
  }
  .routes li {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cmd {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: 6px 6px 6px 14px;
    border-radius: var(--r-control);
    background: #17191d;
    color: #fffaf6;
  }
  .cmd code {
    flex: 1;
    min-width: 0;
    color: inherit;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .cmd button {
    flex: none;
    min-width: 72px;
    height: 32px;
    border: 0;
    border-radius: 7px;
    background: #fffaf6;
    color: #111111;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    transition: scale 120ms ease-out;
  }
  .cmd button:active {
    scale: 0.96;
  }

  @media (forced-colors: active) {
    .cmd {
      border: 1px solid CanvasText;
    }
  }
</style>
