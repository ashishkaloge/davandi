<script lang="ts">
	import '../app.css';
	import { GitHubIcon } from '@davandi/ui/icons';
	import { page } from '$app/state';
	import { BASE, link, REPO } from '#lib/address.ts';
	import { BUFFER, HOME, MCP, POSTIZ, PRIVACY, SCHEDULE, TRAFFIC } from '#lib/site.ts';

	let { children } = $props();
	const MENU = [BUFFER, POSTIZ, MCP, TRAFFIC];
	const GROUPS = [
		{ name: 'Compare', pages: [BUFFER, POSTIZ] },
		{ name: 'Guides', pages: [SCHEDULE, MCP, TRAFFIC] }
	];
	const current = (path: string) => (page.url.pathname === link(path) ? 'page' : undefined);
</script>

<a class="sr-only z-10 rounded-control bg-raised px-4 py-2 focus:not-sr-only focus:absolute focus:top-3 focus:left-3" href="#content">Skip to the text</a>

<header class="mx-auto flex max-w-300 items-center justify-between gap-6 px-5 py-4">
	<a class="flex items-center gap-2.5 text-lg font-semibold" href={link('/')} aria-current={current('/')}>
		<img src="{BASE}/icon.svg" alt="" width="30" height="30" />
		Davandi
	</a>
	<nav class="flex items-center gap-1" aria-label="Main">
		{#each MENU as item (item.path)}
			<a class="rounded-control px-3 py-1.5 text-ink-2 transition hover:bg-hover hover:text-ink aria-[current=page]:text-ink max-lg:hidden" href={link(item.path)} aria-current={current(item.path)}>{item.name}</a>
		{/each}
		<a class="flex items-center gap-2 rounded-control bg-fill px-3 py-1.5 font-medium transition hover:bg-hover" href={REPO}><GitHubIcon class="filled" aria-hidden="true" />GitHub</a>
	</nav>
</header>

<main id="content" tabindex="-1" class="outline-none">{@render children()}</main>

<footer class="mx-auto mt-24 max-w-300 px-5 pb-12 md:mt-32">
	<div class="grid gap-10 rounded-large bg-panel p-6 sm:grid-cols-2 md:p-8 lg:grid-cols-[minmax(0,1fr)_auto_auto_auto] lg:gap-16">
		<div class="max-w-sm">
			<p class="flex items-center gap-2.5 text-lg font-semibold"><img src="{BASE}/icon.svg" alt="" width="26" height="26" loading="lazy" />Davandi</p>
			<p class="mt-3 text-ink-2">A free, open source social media scheduler that runs on your Mac.</p>
		</div>
		{#each GROUPS as group (group.name)}
			<nav aria-label={group.name}>
				<h2 class="text-sm font-medium text-ink-3">{group.name}</h2>
				<ul class="mt-2 space-y-1.5">
					{#each group.pages as item (item.path)}
						<li><a class="underline-offset-3 hover:underline" href={link(item.path)} aria-current={current(item.path)}>{item.name}</a></li>
					{/each}
				</ul>
			</nav>
		{/each}
		<nav aria-label="Davandi">
			<h2 class="text-sm font-medium text-ink-3">Davandi</h2>
			<ul class="mt-2 space-y-1.5">
				<li><a class="underline-offset-3 hover:underline" href={link(HOME.path)} aria-current={current(HOME.path)}>Home</a></li>
				<li><a class="underline-offset-3 hover:underline" href={REPO}>Source code</a></li>
				<li><a class="underline-offset-3 hover:underline" href={link(PRIVACY.path)} aria-current={current(PRIVACY.path)}>Privacy policy</a></li>
			</ul>
		</nav>
	</div>
	<p class="mt-6 max-w-184 text-sm text-ink-3">
		© 2026–2027 Ashish Kaloge. Davandi is free software under the <a class="underline underline-offset-3" href="{REPO}/blob/main/LICENSE">AGPL-3.0 licence</a>. It is
		independent. None of the platforms and products named here runs it or stands behind it, and their names belong to their owners.
	</p>
</footer>
