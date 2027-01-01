<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import { CreateIcon, PreviousIcon } from '@davandi/ui/icons';
	import { Button, Modal, Notice, Select } from '@davandi/ui/primitives';
	import ConnectAgents from '#lib/ConnectAgents.svelte';
	import { Draft } from '#lib/draft.svelte.ts';
	import Editor from '#lib/Editor.svelte';
	import { PLATFORMS, type PlatformId } from '#lib/places.ts';
	import PlatformPicker from '#lib/PlatformPicker.svelte';
	import PostSearch from '#lib/PostSearch.svelte';
	import Reuse from '#lib/Reuse.svelte';
	import { call, type Post } from '#lib/api.ts';
	import { message } from '#lib/state.svelte.ts';
	import { isOut, posts } from '#lib/posts.svelte.ts';
	import Preview from '#lib/Preview.svelte';
	import Targets from '#lib/Targets.svelte';

	let draft = $state.raw(new Draft());
	let discarding = $state(false);
	const day = $derived(page.url.searchParams.get('day') ?? undefined);
	const month = $derived(day?.slice(0, 7) ?? page.url.searchParams.get('month'));
	const account = $derived(page.url.searchParams.get('account') ?? '');
	const used = $derived([...draft.versions, ...draft.shared].map((v) => v.platform));
	let notice = $state('');
	let loading = $state(false);
	function created(list: Post[]) {
		posts.list = [...list, ...posts.list.filter((p) => !list.some((copy) => copy.id === p.id))];
		open(list[0]!.id);
		notice = list.length > 1 ? 'Created ' + list.length + ' drafts. The first is open below.' : 'New draft created.';
	}

	onMount(() => posts.watch());

	/** Keep the editor mounted until the last keystroke is safely stored. */
	beforeNavigate((nav) => {
		if (!draft.dirty && !draft.saving) return;
		nav.cancel();
		if (nav.type === 'leave' || !nav.to) return;
		const url = nav.to.url;
		void draft.canLeave().then((saved) => {
			if (!saved) return;
			if (nav.type === 'popstate') history.go(nav.delta);
			else if (nav.willUnload) location.assign(url);
			else void goto(url);
		});
	});

	/** A new editing session resets the destination times, even between two unsaved drafts. */
	function open(id: number | null, platform?: PlatformId, format?: string) {
		notice = '';
		const next = new Draft(platform && account ? { platform, key: account } : undefined);
		next.open(posts.list.find((p) => p.id === id) ?? null, platform, format);
		draft = next;
		discarding = false;
	}

	let opened: typeof page.url | null = null;
	$effect(() => {
		const url = page.url;
		const { rules, list } = posts;
		if (!rules) return;
		untrack(() => {
			if (opened === url) return draft.follow(list);
			opened = url;
			const id = Number(url.searchParams.get('post'));
			const on = url.searchParams.get('on');
			const platform = on && on in PLATFORMS ? (on as PlatformId) : undefined;
			const show = async () => {
				loading = false;
				if (id > 0 && !posts.list.some((p) => p.id === id)) {
					loading = true;
					try {
						const post = await call<Post | null>('/library/' + id);
						if (opened !== url) return;
						if (!post) throw new Error('This post is no longer available.');
						posts.list = [post, ...posts.list];
					} catch (e) {
						if (opened === url) {
							open(null);
							notice = message(e);
						}
						return;
					} finally {
						if (opened === url) loading = false;
					}
				}
				open(id, platform, url.searchParams.get('as') ?? undefined);
			};
			if (!draft.dirty && !draft.saving) show();
			else void draft.canLeave().then((saved) => {
				if (saved && opened === url) show();
			});
		});
	});
	$effect(() => {
		const id = draft.id;
		const url = new URL(location.href);
		if (loading || !opened || Number(url.searchParams.get('post')) === (id ?? 0)) return;
		// A saved draft needs a reloadable address without losing its calendar context.
		if (id) url.searchParams.set('post', String(id));
		else url.searchParams.delete('post');
		if (!url.searchParams.has('account')) url.searchParams.delete('on');
		url.searchParams.delete('as');
		history.replaceState(history.state, '', url);
	});

	async function fresh() {
		if (await draft.canLeave()) open(null, draft.platform);
	}
</script>

{#if posts.error && posts.error !== draft.error}<Notice>{posts.error}</Notice>{/if}
{#if notice}<p role="status" class="text-sm text-ink-2">{notice}</p>{/if}
{#if posts.rules && !loading}
	<div class="space-y-6 pt-2">
		<div class="flex flex-wrap items-center justify-between gap-3 @min-[64rem]:grid @min-[64rem]:grid-cols-[1fr_auto_1fr]">
			<div class="flex flex-wrap items-center gap-2 empty:hidden @min-[64rem]:empty:block">
				{#if month && /^\d{4}-\d{2}$/.test(month)}
					<Button variant="ghost" class="-ml-3" href={`/schedule?month=${month}${account ? '&account=' + encodeURIComponent(account) : ''}`}><PreviousIcon aria-hidden="true" />Back to schedule</Button>
				{/if}
				{#if posts.brands.length > 1 && !(draft.versions.length && draft.versions.every(isOut))}
					<span class="inline-flex items-center rounded-control bg-fill pl-3">
						<span class="text-sm text-ink-3" aria-hidden="true">Posting as</span>
						<Select
							label="Posting as"
							options={[{ value: '', label: 'Any brand' }, ...posts.brands.map((b) => ({ value: b, label: b }))]}
							value={draft.brand}
							onchange={(brand) => draft.become(brand)}
						/>
					</span>
				{/if}
			</div>
			<div class="order-last w-full @min-[64rem]:order-none @min-[64rem]:w-auto">
				<PlatformPicker value={draft.platform} {used} onpick={(p) => draft.pick(p)} />
			</div>
			<span class="ml-auto flex shrink-0 flex-wrap items-center justify-end gap-2">
				<span class="text-sm whitespace-nowrap text-ink-3" role="status">
					{draft.saving ? 'Saving…' : draft.dirty ? (draft.error || draft.clash ? 'Couldn’t save' : 'Unsaved') : draft.id ? 'Saved' : ''}
				</span>
				{#key draft}<Reuse {draft} oncreated={created} />{/key}
				<Button variant="ghost" class="-mr-3 shrink-0 whitespace-nowrap" onclick={fresh}><CreateIcon aria-hidden="true" />New post</Button>
			</span>
		</div>
		{#if draft.clash}
			<Notice>
				{draft.author ?? 'An agent'} changed this post while you were writing.
				<Button variant="inline" onclick={() => draft.settle('mine')}>Keep mine</Button> or
				<Button variant="inline" onclick={() => draft.settle('theirs')}>take the newer one</Button>.
			</Notice>
		{/if}
		{#if draft.error}
			<Notice>
				<span role="alert">{draft.error}</span>
				{#if draft.dirty && !draft.clash}
					<Button variant="inline" disabled={draft.saving} onclick={() => draft.save()}>Retry</Button>
					<Button variant="inline" disabled={draft.saving} onclick={() => (discarding = true)}>Discard changes</Button>
				{/if}
			</Notice>
		{/if}
		<div class="grid gap-x-6 gap-y-6 @min-[48rem]:grid-cols-[minmax(0,33%)_minmax(0,1fr)] @min-[58rem]:gap-x-10">
			<section aria-label="Preview" class="mx-auto w-full max-w-84 self-start order-2 @min-[48rem]:order-none @min-[48rem]:sticky @min-[48rem]:top-4">
				{#if draft.shown && draft.format}<Preview version={draft.shown} format={draft.format} />{/if}
			</section>
			<div class="min-w-0 space-y-6">
				{#key draft}
					<Editor {draft} />
					<Targets {draft} {day} />
				{/key}
			</div>
		</div>
		<PostSearch current={draft.id} {account} />
		<ConnectAgents />
	</div>
	<Modal bind:open={discarding} title="Discard unsaved changes?">
		<p class="text-ink-2">Only the last saved version will remain.</p>
		{#snippet actions()}
			<Button onclick={() => (discarding = false)}>Keep editing</Button>
			<Button variant="danger" onclick={() => open(draft.id, draft.platform, draft.format?.format)}>Discard</Button>
		{/snippet}
	</Modal>
{:else if !posts.error}
	<div class="h-96 rounded-large bg-fill motion-safe:animate-pulse" role="status"><span class="sr-only">Loading…</span></div>
{/if}
