<script lang="ts">
	import { ExternalIcon, RefreshIcon } from '@davandi/ui/icons';
	import { Button, Notice, Select } from '@davandi/ui/primitives';
	import { planned } from '#lib/format.ts';
	import { PLATFORMS } from '#lib/places.ts';
	import { social, type Source, type SourceComment } from '#lib/social.ts';
	import { message } from '#lib/state.svelte.ts';

	let { source, options }: { source: Source; options: { value: string; label: string }[] } = $props();
	const place = $derived(PLATFORMS[source]);
	const github = $derived(source === 'github');
	let selected = $state('');
	const target = $derived(options.find((o) => o.value === selected)?.value ?? options[0]?.value ?? '');
	let busy = $state(false);
	let error = $state('');
	let result = $state.raw<{ target: string; comments: SourceComment[] }>();
	const comments = $derived(result?.target === target ? result.comments : undefined);

	async function check() {
		if (!target || busy) return;
		const request = target;
		busy = true;
		error = '';
		try {
			const data = await social.comments(source, request);
			if (request === target) result = { target, comments: data.comments };
		} catch (e) {
			if (request === target) error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

<section class="min-w-0 space-y-4">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<h2 class="flex items-center gap-2 font-semibold">
			<place.Icon class="filled" aria-hidden="true" />{github ? 'Issues and pull requests' : 'Video comments'}
		</h2>
		<Button variant="ghost" href={place.href}>Open {place.label}</Button>
	</div>
	{#if target}
		<div class="flex min-w-0 flex-wrap items-center justify-between gap-2">
			<div class="min-w-0 max-w-full rounded-control bg-fill [&_select]:max-w-full [&_select]:truncate [&>span]:max-w-full">
				<Select label={github ? 'Repository' : 'Video'} {options} value={target} onchange={(v) => { selected = v; result = undefined; error = ''; }} />
			</div>
			<Button variant={comments ? 'plain' : 'main'} disabled={busy} onclick={check}>
				<RefreshIcon class={busy ? 'motion-safe:animate-spin' : ''} aria-hidden="true" />
				{busy ? 'Checking…' : comments ? 'Refresh comments' : 'Check comments'}
			</Button>
		</div>
		<p class="text-sm text-ink-3">Up to 25 recent {github ? 'conversation comments, excluding inline code reviews' : 'top-level comments'}. Open a comment on {place.label} to reply.</p>
		{#if error}<Notice>{error}</Notice>{/if}
		{#if comments}
			<ol class="space-y-4">
				{#each comments as c (c.url)}
					<li class="min-w-0 space-y-1 break-words">
						<div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-ink-3">
							<strong class="text-base font-medium wrap-anywhere text-ink">{c.author || 'Reader'}</strong>
							<time datetime={c.at}>{planned(c.at)}</time>
							<a class="inline-flex items-center gap-1 hover:text-accent" href={c.url} target="_blank" rel="noreferrer">{c.context ?? 'View comment'} <ExternalIcon class="size-3.5" aria-hidden="true" /></a>
						</div>
						<p class="wrap-anywhere whitespace-pre-wrap">{c.text}</p>
					</li>
				{:else}
					<li class="text-ink-2">No recent comments.</li>
				{/each}
			</ol>
		{/if}
	{:else}
		<p class="text-ink-2">Sync {place.label} to choose a {github ? 'repository' : 'video'}.</p>
	{/if}
</section>
