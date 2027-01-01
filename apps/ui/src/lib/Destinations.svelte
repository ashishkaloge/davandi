<script lang="ts">
	import { CopyIcon } from '@davandi/ui/icons';
	import { Button, Modal, Select } from '@davandi/ui/primitives';
	import type { Format, Version } from './api.ts';
	import type { Draft } from './draft.svelte.ts';
	import { connectAt, PLATFORMS } from './places.ts';
	import { posts, takes } from './posts.svelte.ts';

	let { draft, source, format }: { draft: Draft; source: Version; format: Format } = $props();
	const key = (v: Format | Version) => `${v.platform} ${v.format}`;
	const blank = $derived(!draft.versions.length);
	const account = $derived(posts.account(source));
	const connection = $derived(posts.destination(source.platform, null, source.account));
	const choices = $derived(posts.accounts(source.platform).filter((a) => a.key));
	const canChoose = $derived(!draft.locked && choices.length && (choices.length > 1 || connection === 'Choose account'));

	function canCopy(f: Format) {
		if (!f.shown || draft.versions.some((v) => key(v) === key(f))) return false;
		if (blank) return !!format.text && !!f.text && key(f) !== key(format);
		if ((f.text && source.text.trim()) || (f.title && source.title.trim())) return true;
		return !!source.media && takes(f, source.media);
	}

	const left = $derived(posts.rules?.formats.filter(canCopy) ?? []);
	let adding = $state(false);
	let chosen = $state<string[]>([]);
	let accounts = $state<Record<string, string>>({});
	const picked = $derived(left.filter((f) => chosen.includes(key(f))));

	function start() {
		chosen = blank ? draft.shared.map(key) : [];
		accounts = Object.fromEntries(left.map((f) => [key(f), draft.accountKey(f)]));
		adding = true;
	}
</script>

<div class="space-y-1">
	<div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
		<div class="flex min-w-0 flex-wrap items-center gap-x-2">
			<h2 class="text-lg font-semibold">{posts.name(format)}</h2>
			{#if canChoose}
				<div class="min-w-0 rounded-control bg-fill text-sm [&>span]:max-w-full [&_select]:min-w-0 [&_select]:truncate">
					<Select
						label={`Account for the ${posts.name(source)}`}
						options={[
							...(!account?.key ? [{ value: '', label: 'Choose account' }] : []),
							...choices.map((a) => ({ value: a.key, label: a.name }))
						]}
						value={account?.key ?? ''}
						onchange={(to) => {
							if (to && to !== account?.key) draft.chooseAccount(source, to);
						}}
					/>
				</div>
			{:else if account}
				<span class="truncate text-sm text-ink-2">{account.name}</span>
			{:else if connection === 'Draft only'}
				<span class="text-sm text-ink-3">Draft only</span>
			{/if}
			{#if !draft.version && (connection === 'Connect' || connection === 'Reconnect')}
				<Button href={connectAt(format.platform)} variant="inline" class="text-sm text-ink-2">{connection}</Button>
			{/if}
		</div>
		{#if left.length}
			<Button variant="ghost" class="-mr-3 ml-auto shrink-0 whitespace-nowrap" onclick={start}>
				<CopyIcon aria-hidden="true" />{blank && draft.shared.length ? 'Edit platforms' : 'Add platforms'}
			</Button>
		{/if}
	</div>
	{#if draft.sharing(format)}
		<div class="flex flex-wrap items-center justify-between gap-x-2 text-sm text-ink-2">
			<span>Shared writing and pictures · {draft.shared.map((f) => posts.name(f)).join(', ')}</span>
			{#if !blank}<Button variant="inline" onclick={() => (draft.shared = [])}>Customise separately</Button>{/if}
		</div>
	{:else if source.status === 'scheduled'}
		<p class="text-sm text-warn">Editing this post or changing its account requires fresh approval.</p>
	{:else if !draft.version && !blank}
		<p class="text-sm text-ink-2">Preview only. Edit to add a separate draft.</p>
	{/if}
</div>

<Modal bind:open={adding} title="Add platforms">
	<p class="mb-3 text-sm text-ink-2">
		{blank
			? 'Write once for all of them. Choose Customise separately to edit each draft on its own.'
			: 'Copy the current draft once. Each copy can be edited separately.'}
	</p>
	<div class="space-y-1">
		{#each left as f (key(f))}
			{const Icon = $derived(PLATFORMS[f.platform].Icon)}
			{const options = $derived(posts.accounts(f.platform).filter((a) => a.key))}
			{const status = $derived(posts.destination(f.platform, null, accounts[key(f)]))}
			<div class="flex flex-wrap items-center gap-x-2 rounded-control px-2.5 hover:bg-hover has-checked:bg-fill">
				<label class="flex min-h-11 flex-1 cursor-pointer items-center gap-3">
					<input class="size-4 accent-accent" type="checkbox" aria-label="Add the {posts.name(f)}" value={key(f)} bind:group={chosen} />
					<Icon class="size-5 shrink-0 filled" aria-hidden="true" />
					<span>{posts.name(f)}</span>
				</label>
				{#if chosen.includes(key(f)) && options.length > 1}
					<div class="max-w-full text-sm [&>span]:max-w-full [&_select]:min-w-0 [&_select]:truncate">
						<Select
							label={`Account for the new ${posts.name(f)}`}
							options={[{ value: '', label: 'Choose account' }, ...options.map((a) => ({ value: a.key, label: a.name }))]}
							value={accounts[key(f)] ?? ''}
							onchange={(to) => (accounts[key(f)] = to)}
						/>
					</div>
				{:else}
					<span class="truncate text-sm text-ink-3">{status === 'Ready' ? options.find((a) => a.key === accounts[key(f)])?.name : status}</span>
				{/if}
			</div>
		{/each}
	</div>
	{#snippet actions()}
		<Button variant="ghost" onclick={() => (adding = false)}>Cancel</Button>
		<Button variant="main" disabled={!picked.length && !(blank && draft.shared.length)} onclick={() => { draft.add(picked, source, accounts); adding = false; }}>
			{blank && draft.shared.length ? 'Apply' : 'Add selected'}
		</Button>
	{/snippet}
</Modal>
