<script lang="ts">
  import { ago, isBlind, osName, type Computer } from '$lib/data/extra';

  let { computer }: { computer: Computer } = $props();
</script>

<div class="row">
  <div class="main">
    <h3>{computer.name}</h3>
    <p class="meta">{osName(computer.os)}{computer.version ? ` · version ${computer.version}` : ' · version not reported'}</p>
  </div>

  <div class="state">
    {#if computer.online}
      <span class="st"><i class="ok" aria-hidden="true"></i>Online</span>
    {:else if computer.last_seen_s_ago === null}
      <span class="st"><i class="off" aria-hidden="true"></i>Never seen</span>
    {:else}
      <span class="st"><i class="off" aria-hidden="true"></i>Last seen {ago(computer.last_seen_s_ago)}</span>
    {/if}
    {#if computer.needs_update}
      <span class="st"><i class="warn" aria-hidden="true"></i>Update needed{computer.min_version ? ` (minimum ${computer.min_version})` : ''}</span>
    {/if}
    {#if isBlind(computer)}
      <span class="st"><i class="warn" aria-hidden="true"></i>Some activity may be missing</span>
    {/if}
  </div>

  <dl class="side">
    <div><dt>Events received</dt><dd class="num">{computer.events.toLocaleString('en-US')}</dd></div>
    <div>
      <dt>Windows and input</dt>
      <dd>{isBlind(computer) ? 'Not both reported' : 'Both reported'}</dd>
    </div>
  </dl>

  {#if isBlind(computer)}
    <p class="why">This computer does not report both the active window and input signals, so Parallax may miss some activity on it.</p>
  {/if}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) auto;
    gap: var(--s-2) var(--s-5);
    align-items: center;
    padding: var(--s-3) 0;
  }
  .main {
    min-width: 0;
  }
  h3 {
    font-family: var(--font);
    font-size: 14px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .meta {
    color: var(--muted);
    font-size: 13px;
    margin-top: 1px;
  }
  .state {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .st i {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--faint);
  }
  .st i.ok {
    background: var(--ok);
  }
  .st i.warn {
    background: var(--warn);
  }
  .side {
    margin: 0;
    display: grid;
    gap: 2px;
    text-align: right;
    font-size: 13px;
  }
  .side > div {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    color: var(--ink);
  }
  .why {
    grid-column: 1 / -1;
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    max-width: 70ch;
  }
  @media (max-width: 860px) {
    .row {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .state,
    .side {
      grid-column: 1 / -1;
      text-align: left;
    }
    .side > div {
      justify-content: flex-start;
    }
  }
</style>
