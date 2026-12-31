<script lang="ts">
  import { Button, Dialog, toast } from '$lib/ui';
  import SettingsSection from './SettingsSection.svelte';
  import { openWebsite } from './site';

  // Export and delete are website actions. This app builds no export and deletes nothing, so every button here
  // either opens the website or asks first and then opens it. The app never claims that data was removed.
  let deleteOpen = $state(false);
  // Where focus was before the dialog opened, so it comes back to the button that opened it.
  let returnFocus: HTMLElement | null = null;

  function askDelete() {
    returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    deleteOpen = true;
  }

  function restoreFocus() {
    const el = returnFocus;
    returnFocus = null;
    // Wait for the dialog to finish closing: a modal dialog makes the page behind it inert until then.
    setTimeout(() => el?.focus(), 0);
  }

  function cancelDelete() {
    deleteOpen = false;
    restoreFocus();
  }

  async function openDeletePage() {
    deleteOpen = false;
    restoreFocus();
    if (await openWebsite('/app/settings/#danger')) {
      toast.show({
        title: 'Opened in your browser',
        message: 'Nothing was deleted in this app. Deleting, if you go ahead, happens on the website.',
        tone: 'info'
      });
    }
  }
</script>

<SettingsSection id="data" title="Your data" about={['Export a copy of your data, or delete your account. Both are done on the website.']}>
  <div class="set-rows">
    <div class="set-row">
      <div class="set-row-text">
        <h3 class="set-h">Export my data</h3>
        <p class="set-text">
          The website builds the export and downloads it there. It includes your profile, computers, projects, tracked time, editor heartbeats, token stats, and events. This app does not make or keep a copy.
        </p>
      </div>
      <div class="set-control">
        <Button icon="external" onclick={() => void openWebsite('/app/settings/#data')}>Export my data</Button>
      </div>
    </div>

    <div class="set-row">
      <div class="set-row-text">
        <h3 class="set-h">Delete my account</h3>
        <p class="set-text">
          Deleting happens on the website only. This app cannot delete your account or any data, and no button on this page deletes anything.
        </p>
        <p class="set-inline-hint">Asks you to confirm first.</p>
      </div>
      <div class="set-control">
        <Button variant="danger" onclick={askDelete}>Delete my account…</Button>
      </div>
    </div>
  </div>
</SettingsSection>

<Dialog
  bind:open={deleteOpen}
  tone="danger"
  title="Delete your account on the website?"
  description="This app deletes nothing. Continuing opens the website's Danger zone, where you confirm the deletion."
  onclose={restoreFocus}
>
  <div class="set-dialog-text">
    <p>The website says this permanently removes your account, computers, events, and tracked time.</p>
    <p>On the website you type your username to confirm. Token stats have their own controls there and are not part of this page.</p>
    <p>The website's wording covers your data on the server. It says nothing about files on this computer.</p>
  </div>
  {#snippet actions()}
    <!-- Cancel comes first so the dialog opens with focus on the safe choice. -->
    <Button onclick={cancelDelete}>Cancel</Button>
    <Button variant="danger" onclick={() => void openDeletePage()}>Open the website's Danger zone</Button>
  {/snippet}
</Dialog>
