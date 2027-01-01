<script lang="ts">
	// Today, one week and one day: the three looks at recent time, under the one sidebar entry.
	import { page } from '$app/state';
	import { TIME_TABS } from './nav';
</script>

<nav aria-label="Look at">
	{#each TIME_TABS as tab (tab.id)}
		<a href={tab.href} aria-current={page.url.pathname === tab.href ? 'page' : undefined}>{tab.label}</a>
	{/each}
</nav>

<style>
	nav {
		display: inline-flex;
		gap: 2px;
		margin-bottom: var(--s-3);
		padding: 3px;
		background: var(--well);
		border-radius: var(--r-control);
	}
	a {
		display: flex;
		align-items: center;
		height: calc(var(--control-h) - 6px);
		padding: 0 var(--s-3);
		border-radius: 8px;
		color: var(--muted);
		font-size: var(--text-md);
		font-weight: 500;
		text-decoration: none;
	}
	a:hover {
		color: var(--ink);
	}
	a[aria-current='page'] {
		background: var(--well-on);
		color: var(--ink);
		font-weight: 600;
	}
	@media (forced-colors: active) {
		a[aria-current='page'] {
			outline: 1px solid Highlight;
		}
	}
</style>
