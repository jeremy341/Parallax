<script lang="ts">
  import { RankedBars, type RankedRow } from '$lib/charts';
  import MoreButton from './MoreButton.svelte';

  /**
   * Ranked bars with the small rows behind a disclosure. Shares still come from `shareOf`, so hiding rows changes no
   * number. The table lists what is shown; opening the rest adds it there too.
   */
  type Props = { title: string; rows: RankedRow[]; meta?: string[]; notes?: string[]; shareOf?: number; empty?: string };
  let { rows, ...rest }: Props = $props();

  const SHOWN = 5;
  let open = $state(false);
  // A disclosure that would hide a single row saves nothing.
  const long = $derived(rows.length > SHOWN + 1);
</script>

<div class="short">
  <RankedBars {...rest} rows={long && !open ? rows.slice(0, SHOWN) : rows} />
  {#if long}
    <MoreButton {open} more="Show {rows.length - SHOWN} more" onclick={() => (open = !open)} />
  {/if}
</div>

<style>
  .short {
    display: grid;
  }
</style>
