<script lang="ts">
  import { Icon } from '$lib/ui';

  /** The disclosure under a shortened list. */
  type Props = { open: boolean; more: string; less?: string; onclick: () => void };
  let { open, more, less = 'Show fewer', onclick }: Props = $props();
</script>

<button type="button" aria-expanded={open} {onclick}>
  {open ? less : more}<Icon name={open ? 'chevron-up' : 'chevron-down'} size={14} />
</button>

<style>
  button {
    display: inline-flex;
    justify-self: start;
    align-self: flex-start;
    align-items: center;
    gap: var(--s-1);
    min-height: var(--control-h-sm);
    margin-top: var(--s-2);
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    font-size: var(--text-sm);
    font-weight: 500;
    color: var(--muted);
    cursor: pointer;
  }
  button:hover {
    color: var(--ink);
  }
</style>
