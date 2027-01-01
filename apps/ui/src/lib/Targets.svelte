<script lang="ts">
	import { tick } from 'svelte';
	import { CalendarIcon, ClockIcon, CopyIcon, SendIcon, TrashIcon } from '@davandi/ui/icons';
	import { Button, IconButton, Modal, Section } from '@davandi/ui/primitives';
	import type { Version } from './api.ts';
	import DuplicateHint from './DuplicateHint.svelte';
	import type { Draft } from './draft.svelte.ts';
	import { date, planned } from './format.ts';
	import { APPROVE, connectAt, PLATFORMS, type PlatformId } from './places.ts';
	import { isOut, posts } from './posts.svelte.ts';
	import { paused } from './planning.ts';
	import { nextSlot } from '#lib/slots.ts';
	import { app } from './state.svelte.ts';

	let { draft, day }: { draft: Draft; day?: string } = $props();

	const key = (v: Version) => `${v.platform} ${v.format}`;
	const ready = $derived(draft.versions.filter((v) => v.status === 'draft' && !paused(v) && !isOut(v) && posts.destination(v.platform, null, v.account) === 'Ready'));
	let excluded = $state<Record<string, boolean>>({});
	const selected = $derived(ready.filter((v) => !excluded[key(v)]));

	/** Work in local wall time until the user schedules a post. */
	const local = (t: number) => new Date(t - new Date(t).getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
	const nextHour = () => {
		const next = new Date(Date.now() + 5 * 60_000);
		next.setHours(next.getHours() + 1, 0, 0, 0);
		return local(next.getTime());
	};
	let shared = $derived(day && /^\d{4}-\d{2}-\d{2}$/.test(day) && day > local(Date.now()).slice(0, 10) ? day + 'T09:00' : nextHour());
	/** What was typed for one version. It stays when that moves to another account. */
	let times = $state<Record<string, string>>({});
	const usesShared = $derived(selected.some((v) => !(key(v) in times)));
	const saved = (v: Version) => (v.due_at && (v.status === 'scheduled' || v.status === 'waiting') ? local(Date.parse(v.due_at)) : '');
	const timeOf = (v: Version) => times[key(v)] ?? (saved(v) || shared);
	const valid = (v: Version) => !paused(v) && Date.parse(timeOf(v)) > app.now && posts.destination(v.platform, timeOf(v), v.account) === 'Ready';

	const start = $derived(day && /^\d{4}-\d{2}-\d{2}$/.test(day) ? Math.max(app.now, Date.parse(day + 'T00:00') - 1) : app.now);
	const slots = $derived.by(() => {
		const available: Record<string, number> = {};
		for (const v of draft.versions) {
			const account = posts.account(v);
			if (!account?.key || isOut(v)) continue;
			const next = nextSlot(account.key, start, posts.list);
			if (next !== null) available[key(v)] = next;
		}
		return available;
	});
	async function edit(v: Version, choose = false) {
		draft.pick(v.platform, v.format);
		await tick();
		const editor = document.getElementById('compose');
		if (choose) editor?.querySelector('select')?.focus({ preventScroll: true });
		editor?.scrollIntoView?.({ block: 'start' });
	}

	let copied = $state('');
	let copyFailed = $state(false);
	const copyText = (v: Version) => [v.text, ...v.comments].filter((s) => s.trim()).join('\n\n');
	async function copy(text: string) {
		copied = '';
		copyFailed = false;
		try {
			await navigator.clipboard.writeText(text);
			copied = text;
		} catch {
			copyFailed = true;
		}
	}
	let asking = $state<Version | null>(null);
	let open = $state(false);
	let checked = $state<Record<string, boolean>>({});
	const receipt = (v: Version) => `${v.id} ${v.account ?? ''}`;
	let sending = $state<{ platform: PlatformId; name: string; send: () => Promise<boolean> }>();
	let sure = $state(false);
	let pending = $state('');
	/** While a file is on its way, a yes would be for the post without it. */
	const waits = $derived(!!pending || draft.adding);
	let scheduled = $state<Version[]>([]);
	const confirmed = $derived(scheduled.length > 0 && !draft.dirty && !draft.error && scheduled.every((v) => draft.versions.includes(v) && v.status === 'scheduled'));
	function setTime(v: Version | undefined, value: string) {
		scheduled = [];
		if (!v) shared = value;
		else times[key(v)] = value;
	}

	async function schedule(v?: Version) {
		const versions = v ? [v] : selected;
		if (pending || !versions.length || !versions.every(valid)) return;
		pending = v ? key(v) : 'batch';
		scheduled = [];
		const at = (target: Version) => new Date(timeOf(target)).toISOString();
		if (v) delete checked[receipt(v)];
		const ok = v ? await draft.schedule(v, at(v)) : await draft.scheduleSelected(versions.map((version) => ({ version, at: at(version) })));
		pending = '';
		if (ok) {
			for (const target of versions) delete times[key(target)];
			scheduled = draft.versions.filter((m) => versions.some((target) => key(target) === key(m))).sort((a, b) => (a.due_at ?? '').localeCompare(b.due_at ?? ''));
		}
	}

	function confirmSend(v: Version) {
		const account = posts.account(v);
		if (!account || paused(v) || posts.destination(v.platform, null, v.account) !== 'Ready') return;
		sending = { platform: v.platform, name: account.name, send: draft.prepareSend(v) };
		delete checked[receipt(v)];
		sure = true;
	}
</script>

{#snippet clock(v?: Version)}
	<input
		type="datetime-local"
		class="h-9 w-64 min-w-0 max-w-full rounded-control bg-fill px-3 text-ink tabular-nums [&::-webkit-datetime-edit-fields-wrapper]:flex [&::-webkit-datetime-edit-fields-wrapper]:gap-0.5 pointer-coarse:h-11 pointer-coarse:text-[1rem]"
		aria-label={v ? `When the ${posts.name(v)} goes out` : 'Shared posting time'}
		value={v ? timeOf(v) : shared}
		min={local(app.now)}
		disabled={!!pending}
		onchange={(e) => setTime(v, e.currentTarget.value)}
	/>
	{#if !(Date.parse(v ? timeOf(v) : shared) > app.now) && (!v || timeOf(v) !== saved(v))}
		<span class="text-sm text-warn">Choose a future time.</span>
		<Button variant="ghost" onclick={() => setTime(v, nextHour())}>Next hour</Button>
	{/if}
{/snippet}

{#snippet says(v: Version)}
	{#if v.status === 'waiting'}
		<span class="text-accent">
			Needs review ·
			{#if v.due_at}{draft.author ? draft.author + ' planned it for ' : ''}{planned(v.due_at)}
			{:else}Sends immediately on approval{/if}
		</span>
	{:else if v.status === 'scheduled'}Goes out {planned(v.due_at!)}
	{:else if v.status === 'sending'}Going out now
	{:else if v.status === 'sent'}Out since {planned(v.sent_at ?? v.due_at!)}
	{:else if v.status === 'partly' || v.sent_at}Published · Needs a look
	{:else if v.status === 'failed'}<span class="text-warn">Check on platform</span>
	{:else if v.status === 'missed'}<span class="text-warn">Missed</span>{/if}
	{#if v.problem}<span class="block text-bad">{v.problem}</span>{/if}
	{#if v.approved_in && v.approved_in !== 'Davandi' && v.status !== 'draft' && v.status !== 'waiting'}
		<span class="block text-ink-3" title={v.approved_at ? planned(v.approved_at) : undefined}>Approved in {v.approved_in}{v.approved_words ? `: “${v.approved_words}”` : ''}</span>
	{/if}
{/snippet}

{#if draft.versions.length}
	<Section title="Destinations">
		{#snippet action()}
			{#if ready.length && !Object.keys(slots).length}
				<Button variant="ghost" class="-mr-3.5" href="/posting#times"><ClockIcon aria-hidden="true" />Set posting times</Button>
			{/if}
		{/snippet}
		<ul class="space-y-1" role="list">
			{#each draft.versions as v (key(v))}
				{const Icon = $derived(PLATFORMS[v.platform].Icon)}
				{const here = $derived(draft.platform === v.platform && draft.format?.format === v.format)}
				{const account = $derived(posts.account(v))}
				{const state = $derived(paused(v) && posts.account(v)?.key ? 'Paused' : posts.destination(v.platform, null, v.account))}
				{const multi = $derived(ready.length > 1 && ready.includes(v))}
				{const moved = $derived(timeOf(v) !== saved(v))}
				{const slot = $derived(slots[key(v)])}
				{const canPlan = $derived(!isOut(v) && state === 'Ready' && !(v.status === 'waiting' && !v.due_at) && (v.status !== 'failed' || checked[receipt(v)]))}
				{const shares = $derived(multi && !(key(v) in times))}
				<li class={['space-y-2 rounded-control px-3 py-2.5', here && 'bg-panel']}>
					<div class="flex flex-wrap items-center gap-x-2.5 gap-y-1">
						{#if multi}
							<input type="checkbox" class="size-4 shrink-0 accent-accent" aria-label="Schedule the {posts.name(v)}" checked={!excluded[key(v)]} disabled={!!pending} onchange={(e) => (excluded[key(v)] = !e.currentTarget.checked)} />
						{/if}
						<Icon class="size-5 shrink-0 filled" aria-hidden="true" />
						<div class="min-w-0 flex-1 basis-44 wrap-anywhere">
							<div class="flex flex-wrap items-baseline gap-x-2">
								<button type="button" class="text-left font-medium hover:underline" aria-current={here ? 'true' : undefined} onclick={() => edit(v)}>
									{posts.name(v)}
								</button>
								{#if account}<span class="text-sm text-ink-2">{account.name}</span>{/if}
								{#if state === 'Draft only'}<span class="text-sm text-ink-3">Draft only</span>
								{:else if v.status === 'draft'}<span class="text-sm text-ink-3">Draft</span>{/if}
							</div>
							<span class="block text-sm text-ink-2">{@render says(v)}</span>
							{#if !isOut(v) && draft.stray(v)}<span class="block text-sm text-warn">This account belongs to {draft.stray(v)}, not {draft.brand}.</span>{/if}
						</div>
						<div class="-mr-1.5 ml-auto flex items-center">
							{#if isOut(v)}
								{#if v.url}<Button variant="ghost" href={v.url} target="_blank" rel="noreferrer">Open</Button>{/if}
							{:else if state === 'Paused'}
								<span class="px-2 text-sm text-warn">Publishing paused</span>
							{:else if state === 'Choose account' && posts.accounts(v.platform).some((a) => a.key)}
								<Button variant="ghost" onclick={() => edit(v, true)}>Choose account</Button>
							{:else if state !== 'Ready'}
								{#if !posts.accounts(v.platform).length && copyText(v)}
									<Button variant="ghost" onclick={() => copy(copyText(v))}><CopyIcon aria-hidden="true" />{copied === copyText(v) ? 'Copied' : 'Copy text'}</Button>
								{/if}
								{#if state !== 'Draft only'}<Button variant="ghost" href={connectAt(v.platform)}>{state === 'Choose account' ? 'Connect' : state}</Button>{/if}
							{:else if shares && !excluded[key(v)]}
								<Button variant="ghost" aria-label="Set another time for the {posts.name(v)}" title="Set another time" disabled={!!pending} onclick={() => (times[key(v)] = shared)}>
									<ClockIcon aria-hidden="true" />{Date.parse(shared) ? planned(new Date(shared).toISOString()) : 'Set another time'}
								</Button>
							{/if}
							{#if canPlan}
								<IconButton icon={SendIcon} label="Post the {posts.name(v)} now" onclick={() => confirmSend(v)} disabled={waits || !!posts.error} />
							{/if}
							<IconButton icon={TrashIcon} label="Delete the {posts.name(v)}" onclick={() => ((asking = v), (open = true))} disabled={!!pending || v.status === 'sending'} />
						</div>
					</div>
					{#if !isOut(v) && account?.key && v.text.trim()}
						<DuplicateHint version={v} account={account.key} />
					{/if}
					<div class="flex flex-wrap items-center gap-x-1.5 gap-y-2 empty:hidden">
						{#if !isOut(v)}
							{#if state !== 'Ready'}
								{#if !posts.accounts(v.platform).length && v.comments.some((s) => s.trim())}
									{#each [v.text, ...v.comments] as part, i (i)}
										{#if part.trim()}
											<Button variant="ghost" onclick={() => copy(part)}>{copied === part ? 'Copied' : i ? 'Copy reply ' + i : 'Copy post'}</Button>
										{/if}
									{/each}
								{/if}
								{#if copyFailed}<span role="alert" class="text-sm text-bad">Select and copy the text in the editor.</span>{/if}
								{#if v.status === 'scheduled'}<Button onclick={() => draft.unschedule(v)}>Unschedule</Button>{/if}
							{:else if v.status === 'waiting' && !v.due_at}
								<Button href={APPROVE.href + (v.account ? '?account=' + encodeURIComponent(v.account) : '')}>Read and approve</Button>
							{:else if v.status === 'failed' && !checked[receipt(v)]}
								<label class="flex items-center gap-2 text-sm">
									<input type="checkbox" class="size-4 accent-accent" bind:checked={checked[receipt(v)]} />
									I checked. It wasn’t published.
								</label>
							{:else if multi}
								{#if !shares && !excluded[key(v)]}
									{@render clock(v)}
									<Button variant="ghost" disabled={!!pending} onclick={() => delete times[key(v)]}>Use shared time</Button>
								{/if}
							{:else}
								{@render clock(v)}
								{#if v.status === 'scheduled' && !moved}
									<Button onclick={() => draft.unschedule(v)}>Unschedule</Button>
								{:else if v.status === 'waiting' && !moved}
									<Button variant="main" disabled={waits || !valid(v) || !!posts.error} onclick={() => draft.approve(v)}>Approve</Button>
								{:else}
									<Button variant="main" disabled={waits || !valid(v) || !!posts.error} onclick={() => schedule(v)}><CalendarIcon aria-hidden="true" />{pending === key(v) ? 'Scheduling…' : v.status === 'scheduled' ? 'Reschedule' : 'Schedule'}</Button>
								{/if}
							{/if}
							{#if slot && canPlan && (!multi || !excluded[key(v)]) && timeOf(v) !== local(slot)}
								<Button variant="ghost" disabled={!!pending} onclick={() => setTime(v, local(slot))}>Use next slot · {planned(new Date(slot).toISOString())}</Button>
							{/if}
						{/if}
					</div>
					{#if state === 'Ready' && !isOut(v) && (!multi || !excluded[key(v)]) && account?.ends_at && posts.destination(v.platform, timeOf(v), v.account) === 'Reconnect'}
						<p class="w-full text-sm text-warn">
							Your {PLATFORMS[v.platform].label} connection ends on {date(account.ends_at)}, before this goes out.
							<a class="underline underline-offset-3" href={connectAt(v.platform)}>Reconnect</a>
						</p>
					{/if}
				</li>
			{/each}
		</ul>
		{#if ready.length > 1}
			<div class="mt-3 flex flex-wrap items-center gap-3 px-3">
				<span class="w-full text-sm text-ink-2">{selected.length} selected{usesShared ? ' · Shared posting time' : ''}</span>
				{#if usesShared}{@render clock()}{/if}
				<Button variant="main" disabled={waits || !selected.length || !selected.every(valid) || !!posts.error} onclick={() => schedule()}><CalendarIcon aria-hidden="true" />{pending === 'batch' ? 'Scheduling…' : 'Schedule selected'}</Button>
			</div>
		{/if}
		{#if confirmed}
			<div class="mt-3 flex flex-wrap items-center justify-between gap-2 px-3 text-sm" role="status">
				<span>Scheduled for {scheduled.length} {scheduled.length === 1 ? 'account' : 'accounts'}</span>
				<Button variant="inline" href={`/schedule?month=${saved(scheduled[0]!).slice(0, 7)}`}>View schedule</Button>
			</div>
		{/if}
		{#if ready.length}
			<p class="mt-2 text-sm text-ink-3">Times are local. Choose Schedule to confirm.</p>
		{/if}
	</Section>
{:else}
	<p class="text-sm text-ink-3">Drafts save as you type. You can review each one before scheduling.</p>
{/if}

<Modal bind:open={sure} title={sending ? `Post it on ${PLATFORMS[sending.platform].label} now?` : ''}>
	<p class="text-ink-2">It goes out within a few seconds, as {sending?.name}, and Davandi can't take it back.</p>
	{#snippet actions()}
		<Button onclick={() => (sure = false)}>Not yet</Button>
		<Button
			variant="main"
			onclick={() => {
				sure = false;
				void sending?.send();
			}}>Post now</Button
		>
	{/snippet}
</Modal>

<Modal bind:open title={asking ? `Delete the ${posts.name(asking)}?` : ''}>
	<p class="text-ink-2">
		{asking && isOut(asking) ? 'It goes from Davandi only. What is already out stays out.' : 'Its text and its time are gone for good. The other platforms stay.'}
	</p>
	{#snippet actions()}
		<Button onclick={() => (open = false)}>Keep it</Button>
		<Button
			variant="danger"
			onclick={() => {
				open = false;
				if (asking) void draft.remove(asking);
			}}>Delete</Button
		>
	{/snippet}
</Modal>
