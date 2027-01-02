<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { afterNavigate } from '$app/navigation';
	import { page } from '$app/state';
	import { ExternalIcon, MenuIcon, RefreshIcon, SidebarIcon } from '@davandi/ui/icons';
	import { Button, IconButton, Modal, NavLink, Notice, Select, Stage } from '@davandi/ui/primitives';
	import { AGENTS } from '#lib/agents.ts';
	import ConnectGitHub from '#lib/ConnectGitHub.svelte';
	import Sidebar from '#lib/Sidebar.svelte';
	import UpdateNotice from '#lib/UpdateNotice.svelte';
	import { ago, date } from '#lib/format.ts';
	import { ANALYTICS, CREATE, INBOX, IN_SETTINGS, SETTINGS, settingsSection, titleOf } from '#lib/places.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { app, message, RANGES } from '#lib/state.svelte.ts';

	/**
	 * The one layout. Sidebar, heading and margins are the same on every page and in every state:
	 * Settings adds its own navigation inside <main>, beside the selected page.
	 */
	let { children } = $props();

	onMount(() => app.start());
	let main: HTMLElement;
	afterNavigate(() => {
		app.menuOpen = false;
		main.scrollTop = 0;
	});

	const path = $derived(page.url.pathname);
	const section = $derived(settingsSection(path));
	const title = $derived(section ? SETTINGS.label : titleOf(path) ?? page.params.name ?? 'Davandi');
	const social = $derived(path === INBOX.href || path === ANALYTICS.href);
	const hasRange = $derived(path === '/github' || path === '/youtube' || path.startsWith('/repo/'));
	const youtube = $derived(app.status?.youtube);
	/** The older of the two, so it never promises more than is there. */
	const last = $derived([app.status?.has_key && app.status.last_sync, youtube?.connected && youtube.last_sync].filter((t) => !!t).sort()[0] || null);
	const updated = $derived(!app.connected ? '' : app.status?.syncing ? 'Updating…' : last ? `Updated ${ago(last, app.now)}` : 'Not updated yet');
	/** GitHub writes this as `2027-03-26 09:00:00 UTC`. */
	const expiry = $derived(app.status?.key_expires?.replace(' UTC', 'Z').replace(' ', 'T') ?? null);
	const expiresSoon = $derived(expiry !== null && Date.parse(expiry) - app.now < 14 * 86_400_000);

	let signInError = $state('');
	const signIn = () => app.signInToYouTube().catch((e) => (signInError = message(e)));
</script>

<svelte:head><title>{path === '/' ? 'Davandi' : `${section?.label ?? title} · Davandi`}</title></svelte:head>
<svelte:window onkeydown={(e) => e.key === 'Escape' && (app.menuOpen = false)} />

<div
	class={[
		'min-h-dvh md:grid motion-safe:transition-[grid-template-columns] motion-safe:duration-200',
		app.sidebarOpen ? 'md:grid-cols-[14.5rem_minmax(0,1fr)]' : 'md:grid-cols-[4rem_minmax(0,1fr)]'
	]}
>
	<Sidebar />

	<Stage id="sheet" class="flex h-dvh min-w-0 flex-col md:rounded-l-large">
		<header class="flex h-13 shrink-0 items-center gap-1 px-3 md:px-4">
			<IconButton
				icon={MenuIcon}
				label="Open menu"
				class="md:hidden"
				aria-expanded={app.menuOpen}
				aria-controls="sidebar"
				onclick={() => (app.menuOpen = true)}
			/>
			<IconButton
				icon={SidebarIcon}
				label={app.sidebarOpen ? 'Collapse sidebar' : 'Expand sidebar'}
				class="max-md:hidden"
				aria-expanded={app.sidebarOpen}
				aria-controls="sidebar"
				onclick={() => app.toggleSidebar()}
			/>
			<h1 class="ml-1 min-w-0 flex-1 truncate text-lg font-semibold">{title}</h1>
			<!-- What only some pages have stands first, so that the rest keeps its place at the edge. -->
			{#if path === CREATE.href}
				{#each AGENTS.filter((a) => a.open) as agent (agent.id)}
					<Button variant="ghost" class="shrink-0 px-2.5!" href={agent.open} aria-label={`Open in ${agent.label}`} title={`Opens the ${agent.label} app with a short prompt. You press send.`}>
						<span><span class="max-lg:hidden">Open in&nbsp;</span>{agent.label}</span><ExternalIcon aria-hidden="true" />
					</Button>
				{/each}
			{/if}
			{#if hasRange}
				<Select label="Time range" options={RANGES} value={app.weeks} onchange={(w) => app.setWeeks(w)} />
			{/if}
			<span class="ml-1 truncate text-sm text-ink-3 max-[26rem]:hidden" role="status">{social ? '' : updated}</span>
			<IconButton icon={RefreshIcon} label={social ? 'Refresh published posts' : 'Update now'} spin={!social && app.status?.syncing} disabled={!social && (!app.connected || app.status?.syncing)} onclick={() => social ? posts.read() : app.refresh()} />
		</header>

		<main bind:this={main} class="@container flex min-h-0 flex-1 overflow-y-auto [scrollbar-gutter:stable]">
			{#if section}
				<nav
					aria-label={SETTINGS.label}
					class="sticky top-0 flex h-full w-14 shrink-0 flex-col gap-0.5 overflow-y-auto px-1.5 py-5 @min-[32rem]:w-46 @min-[32rem]:px-3 @min-[50rem]:w-52"
				>
					{#each IN_SETTINGS as item (item.href)}
						<NavLink href={item.href} active={item === section} title={item.label} class="justify-center @min-[32rem]:justify-start">
							<item.Icon aria-hidden="true" />
							<span class="sr-only @min-[32rem]:not-sr-only">{item.label}</span>
						</NavLink>
					{/each}
				</nav>
			{/if}
			<div class="mx-auto min-w-0 max-w-272 flex-1 self-start px-4 pt-2 pb-16 @min-[42rem]:px-7">
				<!-- The same on every page, so that going from one to another moves nothing. -->
				<div class="mb-4 space-y-2 empty:hidden">
					{#if app.offline}
						<Notice>{app.offline}</Notice>
					{:else if app.status}
						{#if path !== '/general'}<UpdateNotice />{/if}
						{#if app.status.keychain_blocked?.length && path !== '/general'}
							<Notice quiet>A saved sign-in needs attention in Settings → General. Scheduled posts using it may miss their time.</Notice>
						{/if}
						{#if app.status.has_key && app.status.last_error && app.github === 'on'}
							<Notice>
								GitHub's last update didn't finish. {app.status.last_error}
								{#if app.status.last_sync}Its numbers are from {ago(app.status.last_sync, app.now)}.{/if}
							</Notice>
						{:else if !app.status.has_key && app.github === 'on'}
							<Notice>
								Davandi has no GitHub key, so nothing new is being saved from there. <Button variant="inline" onclick={() => (app.addingKey = true)}>Connect GitHub</Button> to go on.
							</Notice>
						{:else if expiry && expiresSoon}
							<Notice>
								Your GitHub key stops working on {date(expiry)}. <Button variant="inline" onclick={() => (app.addingKey = true)}>Add a new one</Button> before then, so no days are lost.
							</Notice>
						{/if}
						{#if youtube?.deleted_after}
							<Notice>
								{signInError} Google ended the YouTube sign-in. <Button variant="inline" onclick={signIn}>Sign in again</Button> before {date(youtube.deleted_after)}, or its numbers have to go.
							</Notice>
						{:else if youtube?.last_error && app.youtube === 'on'}
							<Notice>
								YouTube's last update didn't finish. {youtube.last_error}
								{#if youtube.last_sync}Its numbers are from {ago(youtube.last_sync, app.now)}.{/if}
							</Notice>
						{/if}
					{/if}
				</div>
				{#if section}<h2 class="mt-3 mb-1 text-xl font-semibold">{section.label}</h2>{/if}
				{#if app.status || app.offline}{@render children()}{/if}
			</div>
		</main>
	</Stage>
</div>

<Modal bind:open={app.addingKey} title="Connect GitHub">
	<ConnectGitHub onconnected={() => (app.addingKey = false)} />
</Modal>
