<script lang="ts">
	import { page } from '$app/state';
	import { CloseIcon } from '@davandi/ui/icons';
	import { IconButton, NavLink } from '@davandi/ui/primitives';
	import { num, shortName } from './format.ts';
	import { ANALYTICS, APPROVE, BLUESKY, CREATE, FACEBOOK, GITHUB, INBOX, IN_GITHUB, INSTAGRAM, LINKEDIN, OVERVIEW, type Place, SCHEDULE, SETTINGS, settingsSection, THREADS, X, YOUTUBE } from './places.ts';
	import { app } from './state.svelte.ts';

	/** The same on every page. Only the mark on the current place moves. */
	const pinned = $derived(app.repos.filter((r) => r.pinned && r.visible));
	/** Approving is a part of the schedule, without a place of its own. */
	const active = $derived(settingsSection(page.url.pathname) ? SETTINGS.href : page.url.pathname === APPROVE.href ? SCHEDULE.href : page.url.pathname);
	// Only compact the desktop sidebar. The same links serve the full mobile drawer.
	const compact = $derived(!app.sidebarOpen);
	const labelClass = $derived(compact ? 'md:sr-only' : '');
</script>

{#snippet link({ href, label, Icon }: Place, sub = false)}
	{const iconOnRailOnly = $derived(sub || href === SETTINGS.href)}
	{const waiting = $derived(href === SCHEDULE.href ? app.status?.waiting ?? 0 : 0)}
	<NavLink
		{href}
		active={active === href}
		title={compact ? label : undefined}
		class={['relative', sub && 'pl-9!', (compact || !sub) && 'md:gap-2! md:px-3!']}
	>
		{#if compact || !iconOnRailOnly}
			<Icon class={iconOnRailOnly ? 'hidden md:block' : undefined} aria-hidden="true" />
		{/if}
		<span class={['whitespace-nowrap', labelClass]}>{label}</span>
		{#if waiting}
			<span
				class={['ml-auto min-w-5 rounded-full bg-beat px-1.5 text-center text-sm/5 font-medium text-on-beat tabular-nums', compact && 'md:absolute md:top-0 md:right-0 md:min-w-4 md:px-1 md:text-[0.6875rem]/4']}
				title="Waiting for your yes">{num(waiting)}{' '}<span class="sr-only">waiting for your yes</span></span
			>
		{/if}
	</NavLink>
{/snippet}

{#if app.menuOpen}
	<button class="fixed inset-0 z-20 bg-veil md:hidden" aria-label="Close menu" onclick={() => (app.menuOpen = false)}></button>
{/if}
<nav
	id="sidebar"
	aria-label="Main"
	class={[
		'min-w-0 flex-col gap-0.5 overflow-x-hidden overflow-y-auto bg-ground p-3 md:sticky md:top-0 md:flex md:h-dvh',
		app.menuOpen ? 'fixed inset-y-0 left-0 z-30 flex w-68 shadow-float md:static md:w-auto md:shadow-none' : 'hidden'
	]}
>
	<div class="mb-4 flex h-9 shrink-0 items-center justify-between pl-2">
		<a href="/" class="flex items-center gap-2 text-lg font-semibold tracking-[-0.01em]">
			<img src="/icon.svg" alt="" class="size-6 shrink-0" /><span class={labelClass}>Davandi</span>
		</a>
		<IconButton icon={CloseIcon} label="Close menu" class="md:hidden" onclick={() => (app.menuOpen = false)} />
	</div>
	{#each [CREATE, SCHEDULE, INBOX, ANALYTICS, OVERVIEW] as p (p.href)}{@render link(p)}{/each}
	<div class="mt-4 flex flex-col gap-0.5">
		{@render link(GITHUB)}
		<!-- What belongs to a platform is set in under its name. -->
		{#each pinned as r (r.name)}
			{const href = $derived('/repo/' + r.name)}
			{const name = $derived(shortName(r.name))}
			<NavLink {href} active={active === href} title={r.name} class={compact ? 'pl-9! md:px-2!' : 'pl-9!'}>
				{#if compact}<span aria-hidden="true" class="hidden w-6 shrink-0 text-center text-sm font-medium uppercase md:block">{name.slice(0, 2)}</span>{/if}
				<span class={['min-w-0 flex-1 truncate', labelClass]}>{name}</span>
				{#if r.views_last_7_days.count}
					<span class={['text-sm text-ink-3 tabular-nums', compact && 'md:hidden']} title="Views this week">{num(r.views_last_7_days.count)}</span>
				{/if}
			</NavLink>
		{/each}
		{#each IN_GITHUB as p (p.href)}{@render link(p, true)}{/each}
	</div>
	<div class="mt-4 flex flex-col gap-0.5">
		{#each [YOUTUBE, LINKEDIN, THREADS, X, BLUESKY, INSTAGRAM, FACEBOOK] as p (p.href)}{@render link(p)}{/each}
	</div>
	<div class="mt-auto pt-6">
		{@render link(SETTINGS)}
	</div>
</nav>
