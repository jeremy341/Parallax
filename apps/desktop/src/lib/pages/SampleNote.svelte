<script lang="ts">
  import { Icon } from '$lib/ui';

  type Props = { what: string };
  let { what }: Props = $props();
</script>

<p class="note" role="note">
  <Icon name="info" size={15} />
  <span><strong>Sample data.</strong> {what} are made up to show the layout. The app is not connected to your account yet, so nothing here is yours.</span>
</p>

<style>
  .note {
    display: flex;
    align-items: flex-start;
    gap: var(--s-2);
    margin: 0;
    color: var(--muted);
    font-size: 13px;
    max-width: 78ch;
  }
  .note :global(svg) {
    margin-top: 2px;
    flex: none;
  }
  strong {
    color: var(--muted);
    font-weight: 600;
  }
</style>
