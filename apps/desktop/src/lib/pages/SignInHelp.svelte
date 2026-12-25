<script lang="ts">
  import { Button } from '$lib/ui';

  /**
   * The tracker's local API has no command that starts a sign-in, so these two buttons stay off and the real
   * routes are written out (tracker/crates/cli/src/account.rs, tray/menu.rs).
   */
  type Props = { buttons?: boolean };
  let { buttons = true }: Props = $props();
</script>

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
</style>
