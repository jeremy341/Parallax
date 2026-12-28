<script lang="ts">
  import { Button, Dialog, Icon, InfoButton } from '$lib/ui';
  import type { Area, Change, Edited } from './types';
  import { pictureRange, plural, rangeWords } from './words';

  /** Picks time in the user's own recording and makes it, or an area of it, private. Everything can be undone until the
   *  cut pictures are deleted. */
  type Props = {
    edited: Edited;
    /** When each picture was taken */
    times: number[];
    at: number;
    /** The first and last picture picked, or nothing */
    picked: [number, number] | null;
    area: Area | null;
    size: { width: number; height: number } | null;
    busy: boolean;
    /** The pictures on show are only a part of the recording */
    part?: boolean;
    onchange: (change: Change) => Promise<boolean>;
    onerase: () => Promise<boolean>;
    onshow: (at_ms: number) => void;
  };
  let { edited, times, at, picked = $bindable(), area = $bindable(), size, busy, part = false, onchange, onerase, onshow }: Props = $props();

  let erasing = $state(false);

  const ends = $derived(picked ?? [at, at]);
  const range = $derived(pictureRange(times, ends[0], ends[1]));
  const count = $derived(Math.abs(ends[1] - ends[0]) + 1);
  const all = $derived(count === times.length);
  const which = $derived(picked && count > 1 ? (all ? `${part ? 'all shown' : 'the whole recording'}, ${plural(count, 'picture')}` : `${rangeWords(range)}, ${plural(count, 'picture')}`) : `the picture from ${rangeWords(range)}`);

  async function cut() {
    if (await onchange({ do: 'cut', range })) picked = null;
  }

  function draw() {
    if (!size) return;
    const [width, height] = [Math.round(size.width / 4), Math.round(size.height / 4)];
    area = { x: Math.round((size.width - width) / 2), y: Math.round((size.height - height) / 2), width, height };
  }

  export async function cover() {
    if (area && (await onchange({ do: 'cover', range, at_ms: times[at], ...area }))) {
      area = null;
      picked = null;
    }
  }

  async function erase() {
    if (await onerase()) erasing = false;
  }
</script>

<div class="edit">
  <div class="top">
    <h3>Make something private</h3>
    <InfoButton label="About making something private">
      <p>
        <b>Cut</b> removes time. A reviewer gets none of its pictures, and it no longer counts as covered. Time is covered between two pictures, so a cut reaches from the last picture that stays before
        it to the first one after it.
      </p>
      <p><b>Cover</b> paints over an area and keeps the time. Areas grow a little, to whole blocks of 16 pixels, so that no trace is left at their edge.</p>
      <p>Both count for every kept recording of the same moment. Your own pictures stay as they are until you delete them.</p>
    </InfoButton>
  </div>

  {#if area}
    <p class="which">Drag over what should be hidden, in {which}. The arrow keys move the area, with Shift they change its size.</p>
    <div class="acts">
      <Button size="sm" variant="primary" icon="area" loading={busy} onclick={cover}>Cover this area</Button>
      <Button size="sm" disabled={busy} onclick={() => (area = null)}>Cancel</Button>
    </div>
  {:else}
    <p class="which" role="status">Picked: {which}</p>
    <div class="acts">
      <Button size="sm" onclick={() => (picked = [at, Math.max(at, picked?.[1] ?? at)])}>Start here</Button>
      <Button size="sm" onclick={() => (picked = [Math.min(at, picked?.[0] ?? at), at])}>End here</Button>
      {#if picked}
        <Button size="sm" variant="ghost" onclick={() => (picked = null)}>Only this picture</Button>
      {:else}
        <Button size="sm" variant="ghost" onclick={() => (picked = [0, times.length - 1])}>{part ? 'All shown' : 'Whole recording'}</Button>
      {/if}
      <span class="do">
        <Button size="sm" icon="area" disabled={busy || !size} onclick={draw}>Cover an area</Button>
        <Button size="sm" variant="primary" icon="cut" disabled={busy} onclick={cut}>Cut this time</Button>
      </span>
    </div>
  {/if}

  {#if edited.cuts.length || edited.masks.length}
    <ul>
      {#each edited.cuts as c (`${c.range.start_ms}-${c.range.end_ms}`)}
        <li>
          <Icon name="cut" size={16} />
          <span class="what">Cut, <span class="num">{rangeWords(c.range)}</span></span>
          <Button size="sm" variant="ghost" onclick={() => onshow(c.range.start_ms)}>Show<span class="sr-only"> the cut at {rangeWords(c.range)}</span></Button>
          {#if c.deleted}
            <span class="gone">Pictures deleted</span>
          {:else}
            <Button size="sm" disabled={busy} onclick={() => onchange({ do: 'uncut', range: c.range })}>Undo<span class="sr-only"> the cut at {rangeWords(c.range)}</span></Button>
          {/if}
        </li>
      {/each}
      {#each edited.masks as m (JSON.stringify(m))}
        <li>
          <Icon name="area" size={16} />
          <span class="what">Covered area, <span class="num">{rangeWords(m.range)}</span></span>
          <Button size="sm" variant="ghost" onclick={() => onshow(m.range.start_ms)}>Show<span class="sr-only"> the covered area at {rangeWords(m.range)}</span></Button>
          <Button size="sm" disabled={busy} onclick={() => onchange({ do: 'uncover', mask: m })}>Undo<span class="sr-only"> the covered area at {rangeWords(m.range)}</span></Button>
        </li>
      {/each}
    </ul>
  {/if}

  <!-- Not where only a part is shown: cuts outside it would go too. -->
  {#if edited.cut_pictures && !part}
    <div class="erase">
      <p>{plural(edited.cut_pictures, 'cut picture')} still on this computer, for you only.</p>
      <Button size="sm" variant="danger" icon="trash" disabled={busy} onclick={() => (erasing = true)}>Delete for good</Button>
    </div>
  {/if}
</div>

<Dialog
  bind:open={erasing}
  tone="danger"
  title="Delete the cut pictures?"
  description="{plural(edited.cut_pictures, 'picture')} inside your cuts will be removed from this computer, also from other kept recordings of the same moment. The rest stays. This cannot be undone."
>
  {#snippet actions()}
    <Button onclick={() => (erasing = false)}>Keep them</Button>
    <Button variant="danger" icon="trash" loading={busy} onclick={erase}>Delete</Button>
  {/snippet}
</Dialog>

<style>
  .edit {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding-top: var(--s-3);
    border-top: 1px solid var(--line);
  }
  .top,
  .acts,
  .do,
  .erase {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .do {
    margin-left: auto;
  }
  h3 {
    font-size: 15px;
  }
  .which {
    font-size: 13px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) 0;
    border-top: 1px solid var(--line);
    font-size: 14px;
  }
  li:first-child {
    border-top: 0;
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  .gone,
  .erase p {
    font-size: 13px;
    color: var(--muted);
  }
</style>
