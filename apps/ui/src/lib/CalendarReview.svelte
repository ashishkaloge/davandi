<script lang="ts">
	import { Button, Input, Modal } from '@davandi/ui/primitives';
	import { api, ChangedError, type Account } from './api.ts';
	import { movable, proposedTime, wallTime, type Entry } from './calendar.ts';
	import { PLATFORMS } from './places.ts';
	import { posts } from './posts.svelte.ts';
	import { app, message } from './state.svelte.ts';
	import WholePost from './WholePost.svelte';

	/** A fixed snapshot. The queue can change while the reader checks the post. */
	let { entry, account, day, zone, onsaved, onclose }: {
		entry: Entry;
		account: Account;
		day: string;
		zone: string;
		onsaved: (date: Date) => void;
		onclose: (error: string) => void;
	} = $props();
	const v = $derived(entry.version);
	const Icon = $derived(PLATFORMS[v.platform].Icon);
	const original = $derived(wallTime(new Date(entry.at)));
	let value = $derived(day + original.slice(10));
	const at = $derived(proposedTime(value));
	const dateTime = new Intl.DateTimeFormat('en-GB', {
		day: 'numeric', month: 'short', year: 'numeric', hour: 'numeric', minute: '2-digit', timeZoneName: 'shortOffset'
	});
	const current = $derived(posts.list.find((p) => p.id === entry.post.id));
	const latest = $derived(current?.versions.find((item) => item.id === v.id));
	const stale = $derived(current?.revision !== entry.post.revision || !latest || !movable(latest) ||
		latest.status !== v.status || latest.due_at !== v.due_at || posts.account(latest)?.key !== account.key);
	const changed = 'The post or account changed. Close this review and check the updated schedule.';
	const warning = $derived(posts.error || (stale ? changed
		: !at || Date.parse(at) <= app.now ? 'Choose a valid future time.'
		: posts.destination(v.platform, at, account.key) !== 'Ready' ? 'Reconnect this account before scheduling for that time.'
		: ''));
	/** Not a mistake yet, only the first thing to do. */
	const unchanged = $derived(value === original);
	let error = $state('');
	let busy = $state(false);
	let rejected = $state(false);
	let open = $state(true);
	function close() {
		open = false;
		if (!busy) onclose('');
	}
	async function confirm() {
		if (busy || rejected || warning || unchanged || !at) return;
		if (Date.parse(at) <= Date.now()) {
			error = 'Choose a valid future time.';
			return;
		}
		busy = true;
		error = '';
		const when = new Date(at);
		try {
			const updated = await api.schedule(v.id, at, entry.post.revision, account.key);
			posts.list = posts.list.map((p) => p.id === updated.id && p.revision <= updated.revision ? updated : p);
			void app.poll();
			onsaved(when);
		} catch (e) {
			rejected = e instanceof ChangedError;
			error = rejected ? changed : message(e);
			await posts.read();
			if (!open) onclose(error);
		} finally {
			busy = false;
		}
	}
</script>

<Modal bind:open={() => open, close} title="Review new time">
	<div class="space-y-4">
		<div class="flex items-center gap-2 font-medium">
			<Icon aria-hidden="true" class="size-5 shrink-0 filled" />
			<span class="wrap-anywhere">{posts.name(v)} · {account.name}</span>
		</div>
		<div class="rounded-control bg-panel p-3"><WholePost post={v} format={posts.format(v)} /></div>
		<div class="space-y-2">
			<p class="text-sm text-ink-2">{v.status === 'waiting' ? 'Requested' : 'Scheduled'} · {dateTime.format(new Date(entry.at))}</p>
			<p class="font-medium">New time · {zone}</p>
			<Input type="datetime-local" label="New date and time" min={wallTime(new Date(app.now))} bind:value disabled={busy || rejected} oninput={() => (error = '')} />
			{#if warning || error}<p class="text-sm text-bad" role="alert">{warning || error}</p>
			{:else if unchanged}<p class="text-sm text-ink-2">Choose a different date or time.</p>
			{:else if at}<p class="text-sm text-ink-2">Approval schedules this post for {dateTime.format(new Date(at))}.</p>{/if}
		</div>
	</div>
	{#snippet actions()}
		<Button variant="ghost" disabled={busy} onclick={close}>Cancel</Button>
		<Button variant="main" disabled={busy || rejected || unchanged || !!warning} onclick={confirm}>{busy ? 'Scheduling…' : 'Approve new time'}</Button>
	{/snippet}
</Modal>
