<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import { Button, Notice, Select } from '@davandi/ui/primitives';
	import AccountMetrics from './AccountMetrics.svelte';
	import { ANALYTICS, INBOX, PLATFORMS } from './places.ts';
	import { posts } from './posts.svelte.ts';
	import PublishedList from './PublishedList.svelte';
	import { publishedPosts, publishers, sources, type Published, type Source } from './social.ts';
	import SourceMetrics from './SourceMetrics.svelte';
	import { app } from './state.svelte.ts';

	let { inbox = false, children, sourceInbox, performance }: {
		inbox?: boolean;
		children: Snippet<[Published, string, () => void]>;
		sourceInbox?: Snippet<[Source]>;
		performance?: Snippet<[string, string, number, Published[], (post: Published) => string]>;
	} = $props();

	const platforms = [...publishers, ...sources];
	const options = [{ value: '', label: 'All platforms' }, ...platforms.map((p) => ({ value: p, label: PLATFORMS[p].label }))];
	let loaded = $state(false);
	onMount(() => { void posts.read().finally(() => (loaded = true)); });

	let platform = $state('');
	let filter = $state('');
	let refresh = $state(0);
	let comparing = $state(false);
	const name = (post: Published) => posts.account(post)?.name ?? 'Disconnected account';
	const sourceName = (p: Source) => (p === 'github' ? app.status?.login : app.status?.youtube.channel?.title) || PLATFORMS[p].label;
	const available = $derived(sources.filter((p) => app.status && app[p] !== 'off'));
	const scope = (p: string) => !platform || p === platform;
	const entries = $derived(publishedPosts(posts.list));
	const accounts = $derived.by(() => {
		const choices = new Map<string, string>();
		for (const p of publishers.filter(scope)) {
			for (const a of posts.accounts(p)) {
				if (a.key) choices.set(a.key, PLATFORMS[p].label + ' · ' + a.name);
			}
		}
		for (const v of entries) {
			if (scope(v.platform) && !choices.has(v.account)) choices.set(v.account, PLATFORMS[v.platform].label + ' · Disconnected');
		}
		for (const p of available.filter(scope)) choices.set(p, PLATFORMS[p].label + ' · ' + sourceName(p));
		return Array.from(choices, ([value, label]) => ({ value, label }));
	});
	const shown = $derived(entries.filter((v) => scope(v.platform) && (!filter || v.account === filter)));
	const reports = $derived(available.filter((p) => scope(p) && (!filter || p === filter)));
	const canCompare = $derived(performance && !sources.some((p) => p === platform || p === filter));
	const activeSource = $derived(!shown.length ? reports[0] : undefined);
	function selectPlatform(value: string) {
		platform = value;
		filter = '';
	}
</script>

{#if posts.error}<Notice>{posts.error}</Notice>
{:else if !loaded}<p role="status">Loading…</p>
{:else}
	<div class="mb-4 flex flex-wrap items-center gap-2 [&>span]:min-w-0 [&>span]:max-w-full [&>span]:rounded-control [&>span]:bg-fill [&_select]:max-w-full [&_select]:truncate">
		<Select label="Filter by platform" {options} value={platform} onchange={selectPlatform} />
		{#if accounts.length || filter}
			<Select label="Filter published posts by account" options={[{ value: '', label: 'All accounts' }, ...accounts]} value={filter} onchange={(key) => filter = key} />
		{/if}
		{#if canCompare}
			<Button aria-expanded={comparing} onclick={() => comparing = !comparing}>{comparing ? 'Hide comparison' : 'Compare posts'}</Button>
		{/if}
		{#if platform || filter}<Button variant="ghost" onclick={() => selectPlatform('')}>Clear filters</Button>{/if}
	</div>

	{#if comparing && canCompare}
		{@render performance?.(platform, filter, refresh, shown, name)}
	{/if}

	{#if !shown.length && !reports.length && !(comparing && canCompare)}
		{const Icon = $derived(inbox ? INBOX.Icon : ANALYTICS.Icon)}
		<div class="mx-auto flex min-h-[54dvh] max-w-lg flex-col items-center justify-center gap-3 py-8 text-center">
			<Icon class="mb-2 size-9 text-accent" aria-hidden="true" />
			<h2 class="text-xl font-semibold">{inbox ? 'Conversations in one place' : 'See how your content performs'}</h2>
			{#if accounts.length}
				<p class="max-w-sm text-ink-2">Publish through Davandi to see {inbox ? 'replies' : 'post performance'} for {filter ? 'this account' : 'your accounts'}. Posts from other tools stay there.</p>
				<Button href="/" variant="main">Create a post</Button>
			{:else}
				<p class="max-w-sm text-ink-2">Connect an account to {inbox ? 'check replies, video comments and repository conversations' : 'review posts, videos and repository traffic'}.</p>
				<div class="mt-2 flex flex-wrap justify-center gap-2">
					{#each platforms.filter(scope) as p (p)}
						{const place = $derived(PLATFORMS[p])}
						<Button href={place.href}><place.Icon class="filled" aria-hidden="true" />Connect {place.label}</Button>
					{/each}
				</div>
			{/if}
		</div>
	{:else}
		{#if !inbox}
			<section class="mb-5 space-y-2" aria-label="Account performance">
				<div class="divide-y divide-fill rounded-large bg-panel">
					{#if shown.length}<AccountMetrics entries={shown} {name} {refresh} choose={(key) => filter = key} />{/if}
					{#each reports as source (source)}
						<SourceMetrics {source} name={sourceName(source)} focused={!!platform || !!filter || (!shown.length && reports.length === 1)} />
					{/each}
				</div>
				{#if shown.length}<p class="text-sm text-ink-3">Post totals use the latest saved numbers for each account. Missing counts are excluded.</p>{/if}
			</section>
		{:else if reports.length}
			{#if shown.length || reports.length > 1}
				<div class="mb-5 flex flex-wrap gap-2">
					{#each reports as source (source)}
						{const place = $derived(PLATFORMS[source])}
						<Button onclick={() => selectPlatform(source)}><place.Icon class="filled" aria-hidden="true" />{place.label} comments</Button>
					{/each}
				</div>
			{/if}
			{#if activeSource}
				{#key activeSource + sourceName(activeSource)}{@render sourceInbox?.(activeSource)}{/key}
			{/if}
		{/if}
		{#if shown.length}
			<PublishedList {shown} {name} {inbox} {children} onupdate={() => refresh++} />
		{/if}
	{/if}
{/if}
