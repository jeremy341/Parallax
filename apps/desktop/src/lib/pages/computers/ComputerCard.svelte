<script lang="ts">
  import { Icon } from '$lib/ui';
  import { ago, isBlind, osName, type Computer } from '$lib/data/extra';

  let { computer }: { computer: Computer } = $props();

  const seen = $derived(computer.online ? 'Online' : computer.last_seen_s_ago === null ? 'Never seen' : `Last seen ${ago(computer.last_seen_s_ago)}`);
</script>

<div class="top">
  <span class="tile" aria-hidden="true"><Icon name="computers" size={18} /></span>
  <div class="name">
    <h3>{computer.name}</h3>
    <p class="os">{osName(computer.os)}</p>
  </div>
  <span class="st"><i class={computer.online ? 'ok' : 'off'} aria-hidden="true"></i>{seen}</span>
</div>

<dl>
  <div>
    <dt>Version</dt>
    <dd class="num" class:none={!computer.version}>{computer.version || 'Not reported'}</dd>
  </div>
  <div>
    <dt>Events received</dt>
    <dd class="num">{computer.events.toLocaleString('en-US')}</dd>
  </div>
</dl>

{#if computer.needs_update || isBlind(computer)}
  <ul class="warnings">
    {#if computer.needs_update}
      <li>
        <span class="st"><i class="warn" aria-hidden="true"></i>Update needed{computer.min_version ? ` (minimum ${computer.min_version})` : ''}</span>
      </li>
    {/if}
    {#if isBlind(computer)}
      <li>
        <span class="st"><i class="warn" aria-hidden="true"></i>Some activity may be missing</span>
        <p>This computer does not report both the active window and input signals, so Parallax may miss some activity on it.</p>
      </li>
    {/if}
  </ul>
{/if}

<style>
  .top {
    display: flex;
    align-items: flex-start;
    flex-wrap: wrap;
    gap: var(--s-3);
  }
  .tile {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--r-control);
    background: var(--well);
    color: var(--muted);
  }
  .name {
    flex: 1;
    min-width: 0;
  }
  h3 {
    font-family: var(--font);
    font-size: var(--text-card);
    font-weight: 600;
    line-height: 20px;
    overflow-wrap: anywhere;
  }
  .os {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    line-height: 20px;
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
  dl {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-3);
    margin: var(--s-4) 0 0;
  }
  dt {
    color: var(--muted);
    font-size: var(--text-xs);
  }
  dd {
    margin: 2px 0 0;
    font-size: var(--text-xl);
    font-weight: 600;
    letter-spacing: -0.02em;
    overflow-wrap: anywhere;
  }
  dd.none {
    color: var(--muted);
    font-size: var(--text-md);
    font-weight: 500;
    line-height: 27px;
  }
  .warnings {
    margin: var(--s-4) 0 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--line);
  }
  .warnings li {
    padding-top: var(--s-3);
  }
  .warnings p {
    margin-top: 2px;
    color: var(--muted);
    font-size: var(--text-xs);
  }
</style>
