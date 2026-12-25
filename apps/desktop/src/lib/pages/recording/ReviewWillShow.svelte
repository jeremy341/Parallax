<script lang="ts">
  import { InfoButton } from '$lib/ui';
  import MarkerGlyph from './MarkerGlyph.svelte';
  import MarkerIllustration from './MarkerIllustration.svelte';
  import { MARKERS_TODAY, MARKER_KINDS, MARKER_RULES } from '../recording-plan';
</script>

<section class="review box" aria-labelledby="review-h">
  <div class="head">
    <h2 id="review-h">What review will show, planned</h2>
    <InfoButton label="About What review will show" text={[`What exists today: ${MARKERS_TODAY}`]} />
    <p class="state"><i aria-hidden="true"></i>Not implemented</p>
    <p class="sub">
      Markers point a reviewer at moments in the approved recording to inspect. They are not findings. This describes a
      design, and none of it is built.
    </p>
  </div>

  <MarkerIllustration />

  <ul class="legend" aria-label="Marker kinds">
    {#each MARKER_KINDS as m (m.id)}
      <li>
        <details>
          <summary>
            <span class="glyph"><MarkerGlyph shape={m.shape} size={14} /></span>
            <h3>{m.name}</h3>
            <span class="shape">Shape: {m.shapeWords}</span>
          </summary>
          <p><span class="tag">Triggered by</span> {m.triggeredBy}</p>
          <p><span class="tag">Means</span> {m.means}</p>
          <p class="today"><span class="tag">Today</span> {m.today}</p>
        </details>
      </li>
    {/each}
  </ul>

  <div>
    <h3>Rules for every marker</h3>
    <ul class="rules">
      {#each MARKER_RULES as r (r)}
        <li>{r}</li>
      {/each}
    </ul>
  </div>
</section>

<style>
  .review {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }
  h2 {
    font-family: var(--font);
    font-size: var(--text-card);
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-1) var(--s-3);
  }
  .head p {
    flex-basis: 100%;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }
  .state i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
  }
  .sub {
    font-size: 13px;
    color: var(--muted);
    max-width: 62ch;
  }
  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .legend li {
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
  }
  .legend li:first-child {
    border-top: 0;
    padding-top: 0;
  }
  summary {
    cursor: pointer;
  }
  summary > * {
    display: inline-block;
    vertical-align: middle;
    margin-left: var(--s-2);
  }
  .glyph {
    color: var(--ink);
  }
  h3 {
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
  }
  .shape {
    font-size: 12px;
    color: var(--muted);
  }
  details p {
    margin-top: 6px;
    color: var(--ink);
    max-width: 62ch;
  }
  details p.today {
    color: var(--muted);
    font-size: 13px;
  }
  .tag {
    margin-right: 6px;
    font-weight: 600;
    color: var(--ink);
  }
  .rules {
    list-style: none;
    margin: var(--s-3) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    color: var(--muted);
    font-size: 13px;
  }
  .rules li {
    max-width: 70ch;
  }
</style>
