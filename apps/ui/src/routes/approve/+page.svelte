<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { CheckIcon } from '@davandi/ui/icons';
	import { Badge, Button, Notice } from '@davandi/ui/primitives';
	import { api, ChangedError, type Post, type Version } from '#lib/api.ts';
	import { planned } from '#lib/format.ts';
	import { paused } from '#lib/planning.ts';
	import { connectAt, PLATFORMS, SCHEDULE } from '#lib/places.ts';
	import { forAccount, Posts, waiting } from '#lib/posts.svelte.ts';
	import { app, message } from '#lib/state.svelte.ts';
	import WholePost from '#lib/WholePost.svelte';

	/** Keep the reviewed text and accounts fixed, even if a calendar poll is still in flight. */
	const posts = new Posts();
	onMount(() => { void posts.read(); });

	const filter = $derived(page.url.searchParams.get('account') ?? '');
	const back = $derived(SCHEDULE.href + (filter ? '?account=' + encodeURIComponent(filter) : ''));
	const asks = $derived(waiting(forAccount(posts.list, filter)));
	const destinations = $derived([...new Set(asks.map(({ version }) => {
		const name = posts.account(version)?.name ?? 'Unavailable account';
		return PLATFORMS[version.platform].label + ' · ' + name;
	}))]);
	const soon = $derived(asks.filter((a) => !a.version.due_at).length);
	const ready = (v: Version) => !paused(v, posts) && posts.destination(v.platform, v.due_at, v.account) === 'Ready';
	const canApprove = (v: Version) => ready(v) && (!v.due_at || Date.parse(v.due_at) > app.now);
	const allReady = $derived(asks.every(({ version }) => canApprove(version)));
	let busy = $state(false);
	let error = $state('');
	let done = $state(0);

	async function run(act: () => Promise<Post | Post[]>, n = 0) {
		busy = true;
		error = '';
		try {
			const now = await act();
			posts.list = Array.isArray(now) ? now : posts.list.map((p) => (p.id === now.id ? now : p));
			done += n;
		} catch (e) {
			// Only what was on screen counts, so the reader looks at the new text first.
			error = e instanceof ChangedError ? 'A post or account changed, so nothing was approved. Review the updated list.' : message(e);
			await posts.read();
		} finally {
			busy = false;
			void app.poll();
		}
	}
	const all = () => {
		if (!allReady || posts.error || busy) return;
		const seen = asks.map(({ post, version }) => ({
			version: version.id, revision: post.revision, account: posts.account(version)!.key
		}));
		void run(() => api.approveAll(seen, filter || undefined), seen.length);
	};
	function one(post: Post, v: Version) {
		if (!canApprove(v) || posts.error || busy) return;
		const account = posts.account(v)!.key;
		void run(() => api.approve(v.id, post.revision, account), 1);
	}
	const not = (v: Version) => void run(() => api.unschedule(v.id));
</script>

{#if posts.error}<Notice>{posts.error} <Button variant="inline" onclick={() => posts.read()}>Try again</Button></Notice>{/if}
{#if posts.rules}
	<div class="mx-auto max-w-[46rem] space-y-6 pt-4">
		{#if filter}
			<Button href={back} variant="inline">Back to filtered schedule</Button>
		{/if}
		{#if asks.length}
			{#if asks.length > 1}
				<div class="sheet sticky top-0 z-10 flex flex-wrap items-center justify-between gap-x-6 gap-y-3 rounded-large bg-raised px-5 py-4 shadow-float">
					<div>
						<p class="font-medium">{asks.length} posts are waiting for your yes</p>
						<p class="text-sm text-ink-2">{new Intl.ListFormat('en').format(destinations)}</p>
						<p class="text-sm text-ink-2">
							{#if !allReady}Check the accounts and times below.
							{:else if soon}{soon} will go out immediately.
							{:else}Each will go out at its scheduled time.{/if}
						</p>
					</div>
					<Button variant="main" disabled={busy || !allReady || !!posts.error} onclick={all}>Approve all {asks.length}</Button>
				</div>
			{/if}
			{#if error}<p class="px-5 text-bad" role="alert">{error}</p>{/if}
			<ol class="space-y-3" role="list">
				{#each asks as { post, version: v } (v.id)}
					{const Icon = $derived(PLATFORMS[v.platform].Icon)}
					{const account = $derived(posts.account(v))}
					{const state = $derived(paused(v, posts) ? 'Paused' : posts.destination(v.platform, v.due_at, v.account))}
					<li class="rounded-large bg-panel px-5 py-4">
						<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
							<Icon class="size-5 filled" aria-hidden="true" />
							<h2 class="font-medium">{posts.name(v)}</h2>
							{#if account}<span class="wrap-anywhere text-ink-2">{account.name}</span>{/if}
							{#if post.author}<Badge>{post.author}</Badge>{/if}
						</div>
						<p class="mt-1 text-sm text-ink-2">{v.due_at ? planned(v.due_at) : state === 'Paused' ? 'Waiting for approval' : 'Sends immediately on approval'}</p>
						<div class="mt-3"><WholePost post={v} format={posts.format(v)} /></div>
						<div class="mt-4 flex flex-wrap gap-2">
							{#if state === 'Paused'}
								<span class="self-center text-sm text-warn">Publishing paused</span>
								<Button href="/posting" variant="inline">Posting settings</Button>
							{:else if state === 'Draft only'}
								<span class="self-center text-sm text-ink-2">Draft only</span>
							{:else if state === 'Choose account'}
								<span class="self-center text-sm text-warn">Edit to choose an account.</span>
							{:else if state !== 'Ready'}
								<Button href={connectAt(v.platform)}>{state} {PLATFORMS[v.platform].label}</Button>
							{:else if !canApprove(v)}
								<span class="self-center text-sm text-warn">Choose a later time.</span>
							{:else}
								<Button variant={asks.length === 1 ? 'main' : 'plain'} disabled={busy || !!posts.error} onclick={() => one(post, v)}>{v.due_at ? 'Approve' : 'Approve and send now'}</Button>
							{/if}
							<Button variant="ghost" href={`/?post=${post.id}&on=${v.platform}&as=${v.format}`}>Edit</Button>
							<Button variant="ghost" disabled={busy} onclick={() => not(v)}>Keep as draft</Button>
						</div>
					</li>
				{/each}
			</ol>
		{:else}
			{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
			<div class="rounded-large bg-panel px-5 py-8 text-center">
				<CheckIcon class="mx-auto size-6 text-accent" aria-hidden="true" />
				<p class="mt-3 font-medium">{done ? `${done === 1 ? 'One post' : `${done} posts`} approved` : 'Nothing is waiting for your yes'}</p>
				<p class="mt-1 text-ink-2">{done ? 'They go out at their times, while Davandi runs and your Mac is awake.' : 'Posts awaiting your approval appear here.'}</p>
				{#if !filter}<div class="mt-5"><Button href={back}>See the schedule</Button></div>{/if}
			</div>
		{/if}
	</div>
{:else if !posts.error}
	<div class="h-96 rounded-large bg-fill motion-safe:animate-pulse" role="status"><span class="sr-only">Loading…</span></div>
{/if}
