<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { Button, Notice, Section } from '@davandi/ui/primitives';
	import Accounts from './Accounts.svelte';
	import type { PostStatus } from './api.ts';
	import { PLATFORMS, type PlatformId } from './places.ts';
	import PostList from './PostList.svelte';
	import { posts } from './posts.svelte.ts';

	/** What was written for a platform, and the accounts it goes out from. */
	let { platform }: { platform: PlatformId } = $props();
	const place = $derived(PLATFORMS[platform]);
	const accounts = $derived(posts.accounts(platform));
	const video = $derived(posts.formats(platform).filter((f) => f.shown).every((f) => f.media === 'needs_video'));
	/** Accounts stand on top while there is something to do there. */
	const first = $derived(!accounts.length || page.url.searchParams.has('sign-in') || accounts.some((a) => posts.destination(platform, null, a.key) !== 'Ready'));
	onMount(() => posts.watch());

	const having = (...statuses: PostStatus[]) =>
		posts.list
			.map((post) => ({ post, versions: post.versions.filter((v) => v.platform === platform && statuses.includes(v.status)) }))
			.filter((p) => p.versions.length);
	const lists = $derived([
		{ title: 'Needs you', list: having('waiting', 'missed', 'failed', 'partly') },
		{ title: 'Planned', list: having('scheduled', 'sending').sort((a, b) => a.versions[0]!.due_at!.localeCompare(b.versions[0]!.due_at!)) },
		{ title: 'Drafts', list: having('draft') },
		{ title: 'Out', list: having('sent') }
	].filter((l) => l.list.length));
</script>

{#if posts.error && !posts.rules}<Notice>{posts.error}</Notice>{/if}
{#if posts.rules}
	<div class="space-y-10 pt-4">
		<div class="flex flex-wrap items-start justify-between gap-x-6 gap-y-4">
			<div class="min-w-0">
				<p class="flex items-center gap-3 text-news font-medium tracking-[-0.012em]"><place.Icon class="size-7 filled" aria-hidden="true" />Your {place.label} {video ? 'videos' : 'posts'}</p>
				{#if !accounts.length}<p class="mt-2 max-w-[60ch] text-ink-2">You can save drafts here. Connect {place.label} to schedule or publish.</p>{/if}
			</div>
			<Button variant="main" href={`/?on=${platform}`}>{video ? 'Add a video' : 'Write a post'}</Button>
		</div>
		{#if first}<Accounts {platform} />{/if}
		{#each lists as { title, list } (title)}<Section {title}><PostList {list} empty="" /></Section>{/each}
		{#if !lists.length && accounts.length}<p class="text-ink-2">Nothing here yet. What you write for {place.label} shows up on this page.</p>{/if}
		{#if !first}<Accounts {platform} />{/if}
	</div>
{:else if !posts.error}
	<div class="h-96 rounded-large bg-fill motion-safe:animate-pulse" role="status"><span class="sr-only">Loading…</span></div>
{/if}
