<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { CalendarIcon, CheckIcon, ClockIcon, CreateIcon, NextIcon, PreviousIcon, WarningIcon } from '@davandi/ui/icons';
	import { Button, IconButton, Input, Notice, Section, Segmented, Select } from '@davandi/ui/primitives';
	import type { Account } from '#lib/api.ts';
	import { byDay, dayKey, type Entry, movable, weekOf, weeksOf } from '#lib/calendar.ts';
	import PlanDrafts from './PlanDrafts.svelte';
	import CalendarReview from '#lib/CalendarReview.svelte';
	import { planned, time } from '#lib/format.ts';
	import { APPROVE, PLATFORMS } from '#lib/places.ts';
	import PostList from '#lib/PostList.svelte';
	import { firstWords, forAccount, posts, waiting } from '#lib/posts.svelte.ts';
	import { app } from '#lib/state.svelte.ts';

	onMount(() => posts.watch());
	const today = $derived(dayKey(new Date(app.now)));
	const requested = $derived(page.url.searchParams.get('month'));
	let shown = $derived(requested && /^\d{4}-(0[1-9]|1[0-2])$/.test(requested) && requested !== today.slice(0, 7) ? new Date(requested + '-01T00:00') : new Date());
	const month = $derived(dayKey(shown).slice(0, 7));
	const views = ['Month', 'Week', 'List'].map((value) => ({ label: value, value }));
	let view = $state('Month');
	const weekly = $derived(view === 'Week');
	const grid = $derived(weekly ? weekOf(shown) : weeksOf(shown.getFullYear(), shown.getMonth()).flat());
	const range = $derived(weekly ? grid : grid.filter((d) => d.getMonth() === shown.getMonth()));
	const first = $derived(dayKey(range[0]!));
	const last = $derived(dayKey(range.at(-1)!));
	let selectedDay = $derived(first < today && today <= last ? today : first);
	const zone = new Intl.DateTimeFormat().resolvedOptions().timeZone.replaceAll('_', ' ');
	const period = new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric' });
	const span = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric' });
	const title = $derived(weekly ? span.formatRange(grid[0]!, grid.at(-1)!) : period.format(shown));
	const long = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'long' });
	function move(by: number) {
		shown = weekly ? new Date(shown.getFullYear(), shown.getMonth(), shown.getDate() + by * 7)
			: new Date(shown.getFullYear(), shown.getMonth() + by, 1);
	}

	const accounts = $derived(posts.readyAccounts);
	let filter = $derived(page.url.searchParams.get('account') ?? '');
	const selected = $derived(accounts.find((a) => a.value === filter));
	const unavailable = $derived(!!filter && !selected);
	const filterQuery = $derived(filter ? 'account=' + encodeURIComponent(filter) : '');
	const approve = $derived(APPROVE.href + (filter ? '?' + filterQuery : ''));
	const createFor = (day: string) => `/?day=${day}${selected ? '&on=' + selected.platform + '&' + filterQuery : ''}`;
	// A disconnected account must never widen a review to every account.
	const scoped = $derived(forAccount(posts.list, filter));
	const days = $derived(byDay(scoped));
	const populated = $derived(range.filter((d) => days.has(dayKey(d))));
	const asks = $derived(waiting(scoped));
	const urgent = ['missed', 'failed', 'partly'];
	const needs = $derived(posts.list
		.map((post) => ({ post, versions: post.versions.filter((v) => urgent.includes(v.status)) }))
		.filter((p) => p.versions.length));
	const STATE = { draft: 'Draft', waiting: 'Needs approval', scheduled: 'Scheduled', sending: 'Sending', sent: 'Published', partly: 'Published, needs a look', missed: 'Missed', failed: 'Check on platform' };

	type Picked = { entry: Entry; account: Account };
	let dragging = $state.raw<Picked | null>(null);
	let target = $state('');
	let review = $state.raw<(Picked & { day: string }) | null>(null);
	let error = $state('');
	let saved = $state('');
	function pick(entry: Entry): Picked | null {
		const v = entry.version;
		const account = posts.account(v);
		if (!movable(v) || !account || posts.destination(v.platform, null, v.account) !== 'Ready') return null;
		return { entry, account };
	}
	function propose(picked: Picked, day: string) {
		if (review) return;
		saved = error = '';
		review = { ...picked, day };
	}
	function drag(event: DragEvent, picked: Picked | null) {
		if (!picked || !event.dataTransfer || review) return event.preventDefault();
		event.dataTransfer.clearData();
		event.dataTransfer.setData('application/x-davandi-version', String(picked.entry.version.id));
		event.dataTransfer.effectAllowed = 'move';
		dragging = picked;
	}
	function over(event: DragEvent, day: string) {
		if (!dragging) return;
		event.preventDefault();
		target = day >= today ? day : '';
		if (event.dataTransfer) event.dataTransfer.dropEffect = target ? 'move' : 'none';
	}
	function stopDrag() {
		dragging = null;
		target = '';
	}
	function drop(event: DragEvent, day: string) {
		if (!dragging) return;
		event.preventDefault();
		if (day >= today) propose(dragging, day);
		stopDrag();
	}
</script>

{#snippet entry(e: Entry, roomy = false)}
	{const v = $derived(e.version)}
	{const Icon = $derived(PLATFORMS[v.platform].Icon)}
	{const account = $derived(posts.account(v)?.name)}
	{const picked = $derived(pick(e))}
	{const name = $derived(`${posts.name(v)}${account ? ' · ' + account : ''}, ${time(e.at)}, ${STATE[v.status]}`)}
	<div class={['relative min-w-0 rounded-control transition hover:bg-hover', roomy ? 'bg-panel' : 'bg-fill', v.status === 'sent' && 'opacity-70', dragging?.entry.version.id === v.id && 'opacity-50']}>
		<a
			href={v.status === 'waiting' ? approve : `/?post=${e.post.id}&on=${v.platform}&as=${v.format}&month=${month}${filter ? '&' + filterQuery : ''}`}
			title={name}
			draggable={!roomy && !!picked}
			ondragstart={(event) => drag(event, picked)}
			ondragend={stopDrag}
			class={['block rounded-control', roomy ? 'px-4 py-3' : 'p-2 text-sm', !roomy && picked && 'cursor-grab active:cursor-grabbing']}
		>
			<span class={['flex flex-wrap items-center gap-x-1.5 gap-y-0.5', picked && 'pr-5 pointer-coarse:pr-9', roomy ? 'gap-x-3' : 'text-xs']}>
				<Icon class={['shrink-0 filled', roomy ? 'size-5' : 'size-4']} role="img" aria-label={posts.name(v)} />
				<span class="font-medium tabular-nums whitespace-nowrap">{time(e.at)}</span>
				{#if urgent.includes(v.status)}<WarningIcon class="size-3.5 shrink-0 text-bad" role="img" aria-label={STATE[v.status]} />
				{:else if v.status === 'sent'}<CheckIcon class="size-3.5 shrink-0" role="img" aria-label={STATE[v.status]} />{/if}
				{#if roomy}<span class="text-sm wrap-anywhere text-ink-2">{account ?? PLATFORMS[v.platform].label}</span>{/if}
			</span>
			{#if !roomy && account && (weekly || posts.accounts(v.platform).length > 1)}<span class="mt-1 block truncate text-xs text-ink-3">{account}</span>{/if}
			<span class={['mt-1 block wrap-anywhere', roomy ? 'line-clamp-3' : weekly ? 'line-clamp-5' : 'truncate']}>{roomy || weekly ? v.title || v.text : firstWords([v])}</span>
			<span class={['mt-1 block text-xs', v.status === 'waiting' ? 'font-medium text-accent' : 'text-ink-3', !roomy && !weekly && v.status !== 'waiting' && 'sr-only']}>{STATE[v.status]}</span>
		</a>
		{#if picked}
			<IconButton icon={ClockIcon} label={`Reschedule ${name} · ${firstWords([v]).slice(0, 60)}`} class={roomy ? 'absolute top-2 right-2' : 'absolute top-0.5 right-0'} onclick={() => propose(picked, dayKey(new Date(e.at)))} />
		{/if}
	</div>
{/snippet}

{#if posts.error}<Notice>{posts.error} <Button variant="inline" onclick={() => posts.read()}>Try again</Button></Notice>{/if}
{#if posts.rules}
	<div class="space-y-5 pt-2">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex flex-wrap items-center gap-2">
				<Segmented label="Schedule view" options={views} value={view} onchange={(next) => (view = next)} />
				{#if accounts.length || filter}
					<div class="flex max-w-full items-center rounded-control bg-fill [&>span]:min-w-0 [&_select]:min-w-0 [&_select]:max-w-56 [&_select]:truncate">
						{#if selected}
							{const Icon = $derived(PLATFORMS[selected.platform].Icon)}
							<Icon class="ml-2.5 size-4 shrink-0 filled" aria-hidden="true" />
						{/if}
						<Select label="Filter calendar by account" options={[{ value: '', label: 'All accounts' }, ...accounts, ...(unavailable ? [{ value: filter, label: 'Unavailable account' }] : [])]} value={filter} onchange={(key) => (filter = key)} />
					</div>
				{/if}
			</div>
			<div class="flex flex-wrap gap-2">
				{#key filter}
					<PlanDrafts list={scoped} {zone} onsaved={(date, count) => {
						shown = date;
						error = '';
						saved = count === 1 ? 'Scheduled 1 post.' : 'Scheduled ' + count + ' posts.';
					}} />
				{/key}
				{#if asks.length}
					<Button href={approve}><CheckIcon aria-hidden="true" />Review {asks.length} {asks.length === 1 ? 'post' : 'posts'}</Button>
				{/if}
			</div>
		</div>
		{#if unavailable}<Notice>This account is unavailable. Choose another account to create a post.</Notice>{/if}
		{#if error}<Notice>{error}</Notice>{/if}
		{#if saved}<p class="text-accent" role="status">{saved}</p>{/if}
		{#if needs.length}<Section title={filter ? 'Needs you · All accounts' : 'Needs you'}><PostList list={needs} empty="" /></Section>{/if}
		<section aria-label={title}>
			<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
				<div>
					<h2 class="text-xl font-semibold" aria-live="polite">{title}</h2>
					<span class="inline-flex items-center gap-1.5 text-sm text-ink-3" title="Local time zone"><ClockIcon class="size-3.5" aria-hidden="true" />{zone}</span>
				</div>
				<div class="flex items-center gap-1">
					<Button variant="ghost" onclick={() => (shown = new Date())}><CalendarIcon aria-hidden="true" />Today</Button>
					<IconButton icon={PreviousIcon} label={weekly ? 'The week before' : 'The month before'} onclick={() => move(-1)} />
					<IconButton icon={NextIcon} label={weekly ? 'The week after' : 'The month after'} onclick={() => move(1)} />
				</div>
			</div>
			{#if view !== 'List'}
				<div class="hidden @min-[46rem]:block">
					<div class="mb-1.5 grid grid-cols-7 gap-1.5 text-sm text-ink-3">
						{#each ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] as d (d)}<span class="px-2">{d}</span>{/each}
					</div>
					<ol class="grid grid-cols-7 gap-1.5" role="list">
						{#each grid as d (dayKey(d))}
							{const key = $derived(dayKey(d))}
							{const list = $derived(days.get(key) ?? [])}
							<li
								ondragover={(event) => over(event, key)}
								ondragleave={(event) => { if (!(event.relatedTarget instanceof Node) || !event.currentTarget.contains(event.relatedTarget)) target = ''; }}
								ondrop={(event) => drop(event, key)}
								class={['group relative min-w-0 rounded-control p-1.5', weekly ? 'min-h-80' : 'min-h-27',
									!weekly && d.getMonth() !== shown.getMonth() ? 'opacity-60' : 'bg-panel',
									target === key && 'bg-fill outline-2 outline-accent']}
							>
								<time datetime={key} aria-current={key === today ? 'date' : undefined} class={['mb-1.5 flex size-6 items-center justify-center rounded-full text-sm tabular-nums', key === today ? 'bg-beat font-semibold text-on-beat' : 'text-ink-2']}>{d.getDate()}</time>
								{#if key >= today && !unavailable}
									<a
										href={createFor(key)}
										aria-label={`Create a post for ${long.format(d)}`}
										title={`Create a post for ${long.format(d)}`}
										class={['absolute flex justify-end rounded-control text-ink-3 transition group-hover:opacity-100 group-focus-within:opacity-100 hover:text-ink focus-visible:bg-hover pointer-coarse:opacity-100',
											weekly ? 'opacity-70' : 'opacity-0', list.length ? 'top-1 right-1' : 'inset-0 p-1 hover:bg-hover']}
									>
										<span class="grid size-7 place-items-center rounded-control hover:bg-fill"><CreateIcon class="size-4" aria-hidden="true" /></span>
									</a>
								{/if}
								<div class="space-y-1">{#each list as e (e.version.id)}{@render entry(e)}{/each}</div>
							</li>
						{/each}
					</ol>
					{#if populated.some((d) => days.get(dayKey(d))?.some((e) => pick(e)))}
						<p class="mt-3 text-sm text-ink-3">Drag a post to a day or choose its clock to review a new time.</p>
					{/if}
				</div>
			{/if}
			<div class={['space-y-6', view !== 'List' && '@min-[46rem]:hidden']}>
				{#if last >= today && !unavailable}
					<div class="flex flex-wrap items-center gap-2">
						<Input type="date" label="Date for a new post" min={today} bind:value={selectedDay} />
						{#if selectedDay >= today}<Button href={createFor(selectedDay)}><CreateIcon aria-hidden="true" />Write a post</Button>{/if}
					</div>
				{/if}
				{#each populated as d (dayKey(d))}
					<div>
						<h3 class="mb-2 text-sm font-medium text-ink-2">{long.format(d)}{dayKey(d) === today ? ', today' : ''}</h3>
						<div class="space-y-2">{#each days.get(dayKey(d)) ?? [] as e (e.version.id)}{@render entry(e, true)}{/each}</div>
					</div>
				{/each}
			</div>
			{#if !populated.length && !unavailable}
				<p class="mt-5 text-ink-2">Nothing planned{selected ? ` for ${selected.label}` : ''} in {title}.
					{#if last >= today && view !== 'List'}<span class="hidden @min-[46rem]:inline">Choose a day to write a post.</span>{/if}</p>
			{/if}
		</section>
	</div>
	{#if review}
		<CalendarReview {...review} {zone}
			onsaved={(date) => { review = null; shown = date; saved = 'Scheduled for ' + planned(date.toISOString()) + '.'; }}
			onclose={(problem) => { review = null; error = problem; }}
		/>
	{/if}
{:else if !posts.error}
	<div class="h-96 rounded-large bg-fill motion-safe:animate-pulse" role="status"><span class="sr-only">Loading…</span></div>
{/if}
