<script lang="ts">
	import { CommentIcon, ThumbIcon } from '@davandi/ui/icons';
	import { Button, Modal, Notice, Segmented, TextArea } from '@davandi/ui/primitives';
	import CheckPlatform from '#lib/CheckPlatform.svelte';
	import { COUNT } from '#lib/count.ts';
	import { planned } from '#lib/format.ts';
	import { PLATFORMS } from '#lib/places.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { social, type Action, type Conversation, type Incoming, type Published } from '#lib/social.ts';
	import { message } from '#lib/state.svelte.ts';

	let { post, name }: { post: Published; name: string } = $props();
	let data = $state<Conversation>();
	let busy = $state(false);
	let error = $state('');
	let open = $state(false);
	let question = $state<{ comment: Incoming; action: Action }>();
	let composing = $state('');
	let drafts = $state<Record<string, string>>({});
	let filter = $state<'all' | 'unanswered'>('all');
	const platform = $derived(PLATFORMS[post.platform].label);
	const format = $derived(posts.format(post));
	const count = $derived(COUNT[format?.count ?? 'units']);
	const comments = $derived(data?.comments ?? []);
	const byId = $derived(new Map(comments.map((c) => [c.id, c])));
	const answered = $derived(new Set(comments.filter((c) => c.own && c.parent).map((c) => c.parent)));
	const visible = $derived(filter === 'all' ? comments : comments.filter((c) => !c.own && !c.reply_status && !answered.has(c.id)));

	async function check(confirmed: boolean) {
		if (busy) return;
		busy = true;
		error = '';
		try {
			data = await social.conversation(post.id, confirmed);
			if (!data.comments.some((c) => c.id === composing)) composing = '';
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}

	function review(comment: Incoming, action: Action) {
		question = { comment, action };
		open = true;
	}

	async function confirm() {
		if (busy || !question || !open) return;
		const { comment, action } = question;
		open = false;
		busy = true;
		error = '';
		const key = action.action === 'like' ? 'like_status' : 'reply_status';
		try {
			const result = await social.engage(post.id, action);
			if (result.status !== 'sent') throw new Error('No confirmation received.');
			comment[key] = 'sent';
			if (action.action === 'reply') {
				composing = '';
				delete drafts[comment.id];
			}
		} catch (e) {
			comment[key] = 'uncertain';
			error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

<div class="space-y-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="font-semibold">Conversation</h2>
			<p class="text-sm text-ink-3">{data ? `Checked ${planned(data.checked_at)}` : `Check recent replies on ${platform}.`}</p>
		</div>
		<CheckPlatform {post} inbox {busy} checked={!!data} oncheck={check} />
	</div>
	{#if post.platform === 'x'}
		<p class="text-sm text-ink-3">Up to 10 direct replies from the last 7 days. Open the post on X to respond.</p>
	{:else if post.platform === 'bluesky'}
		<p class="text-sm text-ink-3">Showing two levels of visible replies.</p>
	{/if}
	{#if busy}<p role="status" class="text-sm text-ink-2">Waiting for {platform}…</p>{/if}
	{#if error}<Notice>{error}</Notice>{/if}
	{#if data}
		{#if post.platform === 'linkedin'}
			<p class="text-sm text-ink-3">Shows up to 25 comments and replies from the first five conversations. LinkedIn comment text stays in this view.</p>
		{/if}
		{#if comments.length && post.platform !== 'x'}
			<Segmented label="Conversation filter" options={[{ value: 'all', label: 'All' }, { value: 'unanswered', label: 'Unanswered' }]} value={filter} onchange={(v) => (filter = v)} />
		{/if}
		{#if !visible.length}
			<p class="text-ink-2">{comments.length ? 'No unanswered comments in these results.' : 'No recent replies returned for this post.'}</p>
		{/if}
		<ol class="space-y-4">
			{#each visible as c (c.id)}
				{const parent = $derived(c.parent ? byId.get(c.parent) : undefined)}
				{const draft = $derived(drafts[c.id] ?? '')}
				<li class={['min-w-0 rounded-control py-1', parent && 'ml-4 border-l border-fill pl-4']}>
					<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
						<strong class="wrap-anywhere font-medium">{c.own ? name + ' (you)' : c.author || 'Reader'}</strong>
						{#if c.at}<time datetime={c.at} class="text-sm text-ink-3">{planned(c.at)}</time>{/if}
					</div>
					{#if parent}<p class="truncate text-sm text-ink-3">In reply to {parent.author || 'a reader'} · {parent.text}</p>{/if}
					<p class="mt-1 wrap-anywhere whitespace-pre-wrap">{c.text}</p>
					{#if !c.own && post.platform !== 'x'}
						<div class="-ml-2 mt-1 flex flex-wrap items-center gap-1 text-sm">
							{#if c.reply_status === 'sent' || answered.has(c.id)}
								<span class="px-2 text-ink-3">Replied</span>
							{:else if !c.reply_status && c.can_reply !== false}
								<Button variant="ghost" class="px-2" disabled={busy || !!error} onclick={() => (composing = composing === c.id ? '' : c.id)}>
									<CommentIcon aria-hidden="true" />{composing === c.id ? 'Close reply' : 'Reply'}
								</Button>
							{/if}
							{#if post.platform === 'linkedin'}
								{#if c.like_status === 'sent'}
									<span class="px-2 text-ink-3">Liked</span>
								{:else if !c.like_status}
									<Button variant="ghost" class="px-2" disabled={busy || !!error} onclick={() => review(c, { target: c.id, action: 'like' })}>
										<ThumbIcon aria-hidden="true" />Like
									</Button>
								{/if}
							{/if}
						</div>
						{#if c.reply_status === 'uncertain' || c.like_status === 'uncertain'}
							<p class="text-sm text-warn">Unconfirmed activity. Check {platform} before taking further action.</p>
						{/if}
						{#if c.can_reply !== false && composing === c.id && !c.reply_status && !answered.has(c.id)}
							<div class="mt-2 space-y-3">
								<TextArea label="Reply as {name}" rows={2} value={draft} max={format?.comment} {count} disabled={busy} oninput={(v) => (drafts[c.id] = v)} />
								<Button disabled={busy || !!error || !draft.trim() || !format || count(draft) > format.comment} onclick={() => review(c, { target: c.id, action: 'reply', text: draft })}>Review reply</Button>
							</div>
						{/if}
					{/if}
				</li>
			{/each}
		</ol>
	{/if}
</div>

<Modal bind:open title={question?.action.action === 'like' ? 'Like this comment?' : 'Send this reply?'}>
	{#if question}
		<p class="wrap-anywhere">{platform} · {name}</p>
		<blockquote class="my-4 max-h-36 overflow-y-auto rounded-control bg-fill p-3 wrap-anywhere text-ink-2 whitespace-pre-wrap"><strong>{question.comment.author || 'Reader'}</strong><br />{question.comment.text}</blockquote>
		{#if question.action.action === 'reply'}<p class="wrap-anywhere whitespace-pre-wrap">{question.action.text}</p>{/if}
	{/if}
	{#snippet actions()}
		<Button onclick={() => (open = false)}>Cancel</Button>
		<Button variant="main" disabled={busy} onclick={confirm}>{question?.action.action === 'like' ? 'Confirm like' : 'Send reply'}</Button>
	{/snippet}
</Modal>
