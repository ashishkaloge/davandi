<script lang="ts">
	import { ClockIcon } from '@davandi/ui/icons';
	import { Button, Modal, Notice } from '@davandi/ui/primitives';
	import { call, ChangedError, send, type Post, type Written } from '#lib/api.ts';
	import { paused, type DuplicateMatch } from '#lib/planning.ts';
	import { planned, plural } from '#lib/format.ts';
	import { PLATFORMS, type PlatformId } from '#lib/places.ts';
	import { firstWords, posts } from '#lib/posts.svelte.ts';
	import { app, message } from '#lib/state.svelte.ts';
	import WholePost from '#lib/WholePost.svelte';

	type Plan = {
		post_id: number;
		version_id: number;
		revision: number;
		platform: PlatformId;
		account: string;
		account_name: string;
		at: string;
		draft: Written;
		matches: DuplicateMatch[];
	};
	type Proposal = { timezone: string; plans: Plan[] };
	let { list, zone, onsaved }: {
		list: Post[];
		zone: string;
		onsaved: (date: Date, count: number) => void;
	} = $props();

	// Only consider the calendar's visible account scope. A draft without an
	// explicit destination must be assigned in Create before it can join a batch.
	const drafts = $derived(list.flatMap((post) => post.versions
		.filter((v) => v.status === 'draft' && !v.sent_at && !v.due_at && !v.approved && !!v.account
			&& posts.destination(v.platform, null, v.account) === 'Ready')
		.map((v) => ({
			post, v, reason: paused(v) ? 'Publishing paused' : posts.rules?.posting_times?.[v.account!]?.length ? '' : 'No saved times'
		}))));
	const eligible = $derived(drafts.filter((d) => !d.reason));
	const time = new Intl.DateTimeFormat('en-GB', {
		weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', hour: 'numeric', minute: '2-digit', timeZoneName: 'shortOffset'
	});
	let open = $state(false);
	let chosen = $state.raw<number[]>([]);
	let proposal = $state.raw<Proposal | null>(null);
	let busy = $state(false);
	let error = $state('');
	const changed = 'The drafts, accounts or times changed. Choose drafts again for a new review.';
	const valid = $derived(chosen.length > 0 && chosen.every((id) => eligible.some(({ v }) => v.id === id)));
	const stale = $derived(proposal && (!valid || proposal.plans.some((p) =>
		Date.parse(p.at) <= app.now || posts.destination(p.platform, p.at, p.account) !== 'Ready' ||
		!eligible.some(({ post, v }) => post.id === p.post_id && post.revision === p.revision &&
			v.id === p.version_id && v.account === p.account && posts.account(v)?.name === p.account_name))));
	function choose() {
		proposal = null;
		chosen = chosen.filter((id) => eligible.some(({ v }) => v.id === id));
		error = '';
	}
	function toggle(id: number) {
		chosen = chosen.includes(id) ? chosen.filter((key) => key !== id) : [...chosen, id];
		error = '';
	}

	async function suggest() {
		if (busy || !valid || posts.error) return;
		busy = true;
		error = '';
		try {
			const data = await call<Proposal>('/suggest_schedule', send('POST', { version_ids: chosen }));
			if (data.plans.length !== chosen.length || data.plans.some((p, i) => p.version_id !== chosen[i])) throw new Error(changed);
			proposal = data;
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
	async function approve() {
		if (busy || !proposal || stale || error || posts.error) return;
		const reviewed = proposal;
		if (reviewed.plans.some((p) => Date.parse(p.at) <= Date.now())) {
			error = changed;
			return;
		}
		busy = true;
		try {
			await call<null>('/schedule_plan', send('PUT', reviewed));
			open = false;
			onsaved(new Date(Math.min(...reviewed.plans.map((p) => Date.parse(p.at)))), reviewed.plans.length);
		} catch (e) {
			error = e instanceof ChangedError ? changed : message(e);
			open = true;
		} finally {
			await posts.read();
			busy = false;
		}
	}
</script>

{#if drafts.length}
	<Button disabled={busy} onclick={() => { chosen = []; choose(); open = true; }}>
		<ClockIcon aria-hidden="true" />Plan drafts
	</Button>
{/if}

{#if open}
	<Modal bind:open title={proposal ? 'Review posting times' : 'Plan drafts'}>
		<div class="space-y-4">
			{#if proposal}
				<p class="text-sm text-ink-2">Check each post and time in {zone}.{#if proposal.plans.length > 1} Approval schedules all {proposal.plans.length} together.{/if}</p>
				<ol class="space-y-3" role="list">
					{#each proposal.plans as plan, n (plan.version_id)}
						{const v = $derived(plan.draft)}
						{const Icon = $derived(PLATFORMS[v.platform].Icon)}
						<li class="space-y-2 rounded-control bg-panel p-3 wrap-anywhere">
							<div class="flex items-center gap-2 font-medium">
								<Icon class="size-5 shrink-0 filled" aria-hidden="true" />
								<span>{n + 1}. {posts.name(v)} · {plan.account_name}</span>
							</div>
							<time class="block text-sm font-medium text-accent" datetime={plan.at}>{time.format(new Date(plan.at))}</time>
							<WholePost post={v} format={posts.format(v)} />
							{#if plan.matches.length}
								<Notice>
									{#each plan.matches as match (match.version_id)}
										{const index = $derived(chosen.indexOf(match.version_id))}
										<p class="text-sm">{match.similarity === 'same' ? 'Same' : 'Similar'} text in
											{#if index >= 0}draft {index + 1} of this plan.
											{:else}post #{match.post_id} · {match.status}{match.at ? ' · ' + planned(match.at) : ''}{/if}
										</p>
									{/each}
								</Notice>
							{/if}
						</li>
					{/each}
				</ol>
			{:else}
				<p class="text-sm text-ink-2">Choose up to 200 drafts in posting order. Each account uses its next free saved times in {zone}. Nothing is scheduled until you approve.</p>
				{#if chosen.length || (eligible.length > 1 && eligible.length <= 200)}
					<Button variant="inline" disabled={busy} onclick={() => { chosen = chosen.length ? [] : eligible.map(({ v }) => v.id); error = ''; }}>
						{chosen.length ? 'Clear selection' : 'Select all ' + eligible.length}
					</Button>
				{/if}
				{#if drafts.length > eligible.length}
					<p class="text-sm text-ink-2">Check paused accounts and saved times in <Button variant="inline" href="/posting">Posting settings</Button>.</p>
				{/if}
				{#if !drafts.length}<p>No drafts available in this view.</p>{/if}
				{#each drafts as { v, reason } (v.id)}
					{const index = $derived(chosen.indexOf(v.id))}
					<label class="flex cursor-pointer items-start gap-3 rounded-control bg-panel p-3">
						<input type="checkbox" class="mt-1 size-4 shrink-0 accent-accent" checked={index >= 0}
							disabled={!!reason || busy || (index < 0 && chosen.length >= 200)} onchange={() => toggle(v.id)} />
						<span class="min-w-0 wrap-anywhere">
							<span class="block text-sm text-ink-2">{index >= 0 ? (index + 1) + '. ' : ''}{posts.name(v)} · {posts.account(v)?.name}</span>
							<span class="line-clamp-2">{firstWords([v])}</span>
							{#if reason}<span class="text-sm text-ink-3">{reason}</span>{/if}
						</span>
					</label>
				{/each}
			{/if}
			{#if error || posts.error || stale || (chosen.length && !valid)}
				<p class="text-sm text-bad" role="alert">{error || posts.error || changed}</p>
			{/if}
		</div>
		{#snippet actions()}
			{#if proposal}
				<Button variant="ghost" disabled={busy} onclick={choose}>Choose drafts</Button>
				<Button variant="main" disabled={busy || !!stale || !!error || !!posts.error} onclick={approve}>
					{busy ? 'Scheduling…' : 'Approve and schedule ' + plural(proposal.plans.length, 'post')}
				</Button>
			{:else}
				<Button variant="ghost" disabled={busy} onclick={() => (open = false)}>Cancel</Button>
				<Button variant="main" disabled={busy || !valid || !!posts.error} onclick={suggest}>{busy ? 'Finding times…' : 'Suggest times'}</Button>
			{/if}
		{/snippet}
	</Modal>
{/if}
