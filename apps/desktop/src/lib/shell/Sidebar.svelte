<script lang="ts">
  import { page } from '$app/state';
  import { Icon } from '$lib/ui';
  import { daemon } from '$lib/stores/daemon.svelte';
  import { recorder } from '$lib/stores/recorder.svelte';
  import { NAV } from './nav';
  import Logo from './Logo.svelte';
  import MockBadge from './MockBadge.svelte';
  import ThemeSwitch from './ThemeSwitch.svelte';

  const active = (href: string) => page.url.pathname === href || page.url.pathname.startsWith(href + '/');

  const recording = $derived(recorder.phase === 'on' ? 'On' : recorder.phase === 'paused' ? 'Paused' : null);

  const s = $derived(daemon.status);
  const name = $derived(s?.username ?? (daemon.phase === 'loading' ? '' : 'Not signed in'));
  // Only a problem earns a second line; when all is well the name stands alone.
  const problem = $derived.by(() => {
    if (!s) return null;
    if (s.problem) return 'Cannot read the tracker';
    if (!s.reachable) return 'Tracker not running';
    if (s.token_rejected) return 'Sign-in expired';
    if (!s.username) return null;
    if (s.upload_error) return 'Upload failing';
    return null;
  });
</script>

<!-- Runs to the top of the window, so its empty areas move the window like the title bar does. -->
<aside class="side" data-tauri-drag-region>
  <a class="brand" href="/today" aria-label="Parallax, Today">
    <Logo size={28} />
    <span>Parallax</span>
  </a>

  <nav aria-label="Main">
    <ul>
      {#each NAV as item, i (item.id)}
        <!-- Your time first, then this computer and the app. The order itself is fixed. -->
        <li class:group={item.id === 'computers'}>
          <a href={item.href} aria-current={active(item.href) ? 'page' : undefined} title={i < 9 ? `${item.label} (Ctrl+${i + 1})` : item.label} aria-keyshortcuts={i < 9 ? `Control+${i + 1} Meta+${i + 1}` : undefined}>
            <Icon name={item.icon} size={18} />
            <span class="lbl">{item.label}</span>
            {#if item.note}<span class="note">{item.note}</span>{/if}
            {#if item.id === 'recording' && recording}<span class="rec" class:on={recorder.phase === 'on'}><i aria-hidden="true"></i>{recording}</span>{/if}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  <div class="foot">
    <MockBadge />
    <ThemeSwitch />
    <div class="who" title={problem ?? s?.server ?? undefined}>
      <span class="avatar" class:flag={problem} aria-hidden="true">{(s?.username ?? '?').slice(0, 1).toUpperCase()}</span>
      <span class="wt">
        <span class="un">{name || ' '}</span>
        {#if problem}
          <span class="problem" role="status"><i aria-hidden="true"></i>{problem}</span>
        {/if}
      </span>
    </div>
    <div class="ver mono">{daemon.info ? `v${daemon.info.app_version}` : ' '}</div>
  </div>
</aside>

<style>
  .side {
    width: var(--rail-w);
    flex: none;
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    padding: var(--s-4) var(--s-3);
    border-right: 1px solid var(--line);
    background: var(--surface);
    min-height: 0;
    overflow-y: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 var(--s-2);
    color: var(--ink);
    text-decoration: none;
    font-size: 21px;
    font-weight: 800;
    letter-spacing: -0.04em;
    border-radius: var(--r-control);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  li.group {
    margin-top: var(--s-4);
  }
  nav a {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 38px;
    padding: 0 var(--s-3);
    border-radius: var(--r-control);
    color: var(--muted);
    text-decoration: none;
    font-size: var(--text-md);
    font-weight: 500;
  }
  /* Pointing at a page lays the dither under it, as pointing at a question does on the website. */
  nav a:hover {
    background: var(--dither);
    color: var(--ink);
  }
  nav a:active {
    translate: 0 2px;
  }
  /* The current page is a slab: the same raised block as the logo's, its side in deep orange. */
  nav a[aria-current='page'] {
    background: var(--accent);
    box-shadow: 0 3px 0 var(--accent-deep);
    color: var(--accent-ink);
    font-weight: 700;
  }
  .lbl {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    font-size: var(--text-xs);
    font-weight: 400;
    color: var(--muted);
  }
  nav a[aria-current='page'] :is(.note, .rec) {
    color: var(--accent-ink);
  }
  .rec {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    font-weight: 500;
    color: var(--ink);
  }
  .rec i {
    width: 8px;
    height: 8px;
    background: var(--warn);
  }
  nav a[aria-current='page'] .rec i {
    outline: 2px solid var(--hero-paper);
  }
  .rec.on i {
    background: var(--off);
  }
  .foot {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: var(--s-2) var(--s-3);
  }
  .avatar {
    position: relative;
    flex: none;
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    background: var(--ink);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
  }
  .wt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .un {
    font-size: var(--text-md);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .problem {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--muted);
  }
  .problem i {
    width: 6px;
    height: 6px;
    background: var(--off);
    flex: none;
  }
  .ver {
    padding: 0 var(--s-3);
    font-size: var(--text-xs);
    color: var(--muted);
  }

  /* Narrow window (760 min): icons only. Labels stay as accessible names and tooltips. */
  @media (max-width: 899px) {
    .side {
      width: var(--rail-w-narrow);
      padding-inline: 8px;
      align-items: stretch;
    }
    .brand {
      justify-content: center;
      padding: 0;
    }
    .brand span {
      display: none;
    }
    nav a {
      justify-content: center;
      padding: 0;
      position: relative;
    }
    .lbl,
    .note,
    .wt {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      flex: none;
    }
    .ver,
    .foot :global(.mock) {
      display: none;
    }
    /* Only the dot fits, on the icon's corner. */
    .rec {
      position: absolute;
      top: 7px;
      right: 9px;
      font-size: 0;
    }
    /* No room for the words, so the avatar carries a dot and the words stay for screen readers. */
    .avatar.flag::after {
      content: '';
      position: absolute;
      top: -1px;
      right: -1px;
      width: 9px;
      height: 9px;
      border: 2px solid var(--surface);
      background: var(--off);
    }
    .who {
      justify-content: center;
      padding: 0;
    }
  }
  /* A short window (560 min): close the rows up so the theme switch and the account stay in view. */
  @media (max-height: 640px) {
    .side {
      gap: var(--s-3);
      padding-block: var(--s-3);
    }
    ul {
      gap: 2px;
    }
    nav a {
      min-height: 34px;
    }
    li.group {
      margin-top: var(--s-2);
    }
    .who {
      padding-block: 0;
    }
  }
  @media (max-height: 520px) {
    .side {
      gap: var(--s-2);
      padding-block: var(--s-2);
    }
    nav a {
      min-height: 30px;
    }
    li.group {
      margin-top: var(--s-1);
    }
  }
  @media (forced-colors: active) {
    nav a[aria-current='page'] {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
  }
</style>
