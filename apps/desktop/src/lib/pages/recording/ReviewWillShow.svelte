<script lang="ts">
  import MarkerGlyph from './MarkerGlyph.svelte';
  import MarkerIllustration from './MarkerIllustration.svelte';
  import { MARKERS_TODAY, MARKER_KINDS, MARKER_RULES } from '../recording-plan';
</script>

<section class="review box" aria-labelledby="review-h">
  <div class="sec-head">
    <h2 id="review-h">What review will show, planned</h2>
    <p class="state"><i aria-hidden="true"></i>Not implemented</p>
    <p class="sub">
      Markers point a reviewer at moments in the approved recording to inspect. They are not findings. This describes a
      design, and none of it is built.
    </p>
  </div>

  <MarkerIllustration />

  <ul class="legend" aria-label="Marker kinds">
    {#each MARKER_KINDS as m (m.id)}
      <li class="kind {m.id}">
        <div class="kind-head">
          <span class="glyph"><MarkerGlyph shape={m.shape} size={14} /></span>
          <h3>{m.name}</h3>
          <span class="shape">Shape: {m.shapeWords}</span>
          <span class="planned">Planned</span>
        </div>
        <p><span class="tag">Triggered by</span> {m.triggeredBy}</p>
        <p><span class="tag">Means</span> {m.means}</p>
        <p class="today"><span class="tag">Today</span> {m.today}</p>
      </li>
    {/each}
  </ul>

  <div class="rules-wrap">
    <div class="rules-head">
      <h3>Rules for every marker</h3>
      <span class="planned">Planned</span>
    </div>
    <ul class="rules">
      {#each MARKER_RULES as r (r)}
        <li>{r}</li>
      {/each}
    </ul>
  </div>

  <p class="lastline">
    <span class="tag">What exists today</span> {MARKERS_TODAY}
  </p>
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
  .state {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin: var(--s-1) 0 0;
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
    margin-top: var(--s-1);
    max-width: 62ch;
  }
  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .kind {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: var(--s-4) 0;
    border-top: 1px solid var(--line);
  }
  .kind:first-child {
    border-top: 0;
    padding-top: 0;
  }
  .kind-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--s-1) var(--s-3);
  }
  .glyph {
    display: flex;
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
  .planned {
    margin-left: auto;
    font-size: 13px;
    color: var(--muted);
  }
  .kind p {
    color: var(--ink);
    max-width: 62ch;
  }
  .kind p.today {
    color: var(--muted);
    font-size: 13px;
  }
  .lastline {
    font-size: 13px;
    color: var(--muted);
    max-width: 62ch;
  }
  .tag {
    margin-right: 6px;
    font-weight: 600;
    color: var(--ink);
  }
  .rules-head {
    display: flex;
    align-items: baseline;
    gap: var(--s-3);
  }
  .rules {
    list-style: none;
    margin: var(--s-3) 0 0;
    padding: 0;
    color: var(--muted);
    font-size: 14px;
  }
  .rules li {
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
    max-width: 62ch;
  }
  .rules li:first-child {
    border-top: 0;
    padding-top: 0;
  }
</style>
