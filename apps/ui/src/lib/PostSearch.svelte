<script lang="ts">
	import { Input, Section } from '@davandi/ui/primitives';
	import { call, type Post } from './api.ts';
	import PostList from './PostList.svelte';
	import { forAccount, posts } from './posts.svelte.ts';
	import { message } from './state.svelte.ts';

	let { current, account }: { current: number | null; account: string } = $props();
	let query = $state('');
	let published = $state(false);
	let found = $state.raw<Post[]>([]);
	let error = $state('');
	let loading = $state(false);
	const filter = $derived(query.trim());
	const latest = $derived(posts.list[0]?.updated_at);
	const searching = $derived(!!filter || published);
	const recent = $derived(forAccount(posts.list, account).filter((p) => p.versions.some((v) => v.status !== 'sent')));
	const list = $derived((searching ? found : recent).map((post) => ({ post, versions: post.versions })));

	$effect(() => {
		const params = new URLSearchParams({ query: filter, account });
		error = '';
		found = [];
		loading = searching;
		if (!searching) return;
		// Refresh visible results when the queue changes, including edits from other agents.
		void latest;
		const controller = new AbortController();
		const { signal } = controller;
		const timer = setTimeout(async () => {
			try {
				const result = await call<Post[]>('/library?' + params, { signal });
				if (!signal.aborted) found = result;
			} catch (e) {
				if (!signal.aborted) error = message(e);
			} finally {
				if (!signal.aborted) loading = false;
			}
		}, 220);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	});
</script>

<Section title={searching ? 'Post history' : 'Drafts and planned posts'}>
	<div class="mb-3 flex flex-wrap items-center gap-3 text-sm">
		<div class="min-w-32 flex-1">
			<Input type="search" label="Search all posts" placeholder="Search all posts, including published" bind:value={query} />
		</div>
		<label class="flex items-center gap-2 text-ink-2">
			<input type="checkbox" class="size-4 accent-accent" onchange={(e) => published = e.currentTarget.checked} disabled={!!filter} checked={!!filter || published} />
			Include published
		</label>
	</div>
	{#if error}<p role="alert" class="text-bad">{error}</p>
	{:else if loading}<p role="status" class="text-ink-2">Searching…</p>
	{:else}
		<PostList {list} {current} empty={searching ? 'No posts found.' : 'Your drafts and planned posts will appear here.'} />
		{#if found.length === 200}<p class="text-sm text-ink-3">Showing the latest 200 matches. Refine your search to see older posts.</p>{/if}
	{/if}
</Section>
