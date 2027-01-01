<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Notice, Select } from '@davandi/ui/primitives';
	import { planned, published } from './format.ts';
	import { ANALYTICS, INBOX, PLATFORMS } from './places.ts';
	import { firstWords, posts } from './posts.svelte.ts';
	import type { Published } from './social.ts';
	import { app } from './state.svelte.ts';

	let { shown, name, inbox, children, onupdate }: {
		shown: Published[];
		name: (post: Published) => string;
		inbox: boolean;
		children: Snippet<[Published, string, () => void]>;
		onupdate: () => void;
	} = $props();
	const destination = $derived(inbox ? ANALYTICS : INBOX);
	let picked = $derived(Number(page.url.searchParams.get('post')));
	const selected = $derived(shown.find((v) => v.id === picked) ?? shown[0]);
	const ready = $derived(selected && posts.destination(selected.platform, null, selected.account) === 'Ready');
</script>

{#if selected}
	<div class="grid min-w-0 gap-5 pt-2 @min-[47rem]:grid-cols-[16rem_minmax(0,1fr)] @min-[47rem]:gap-7">
		<aside class="min-w-0 space-y-3 @min-[47rem]:sticky @min-[47rem]:top-4 @min-[47rem]:self-start" aria-label="Published posts">
			<h2 class="px-2 font-medium">Published posts</h2>
			<div class="rounded-control bg-fill @min-[47rem]:hidden [&>span]:w-full [&_select]:w-full [&_select]:min-w-0 [&_select]:truncate">
				<Select label="Choose published post" options={shown.map((v) => ({ value: v.id, label: `${name(v)} · ${firstWords([v])}` }))} value={selected.id} onchange={(id) => (picked = id)} />
			</div>
			<ul class="hidden max-h-[calc(100dvh-11rem)] space-y-1 overflow-y-auto p-1 @min-[47rem]:block">
				{#each shown as v (v.id)}
					{const place = $derived(PLATFORMS[v.platform])}
					<li>
						<button type="button" class={['w-full rounded-control p-3 text-left transition hover:bg-hover', selected.id === v.id && 'bg-fill']} aria-pressed={selected.id === v.id} onclick={() => (picked = v.id)}>
							<span class="flex items-center gap-2 text-sm">
								<place.Icon class="filled" role="img" aria-label={place.label} />
								<span class="min-w-0 flex-1 truncate font-medium">{name(v)}</span>
								<span class="text-ink-3">{published(v.sent_at, app.now)}</span>
							</span>
							<span class="mt-1.5 line-clamp-2 wrap-anywhere text-ink-2">{firstWords([v])}</span>
						</button>
					</li>
				{/each}
			</ul>
		</aside>
		{const place = $derived(PLATFORMS[selected.platform])}
		<div class="min-w-0 space-y-6">
			<section class="rounded-large bg-panel px-5 py-4">
				<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
					<place.Icon class="size-5 filled" role="img" aria-label={place.label} />
					<h2 class="min-w-0 flex-1 truncate font-medium">{name(selected)}</h2>
					<span class="text-sm text-ink-3">{planned(selected.sent_at)}</span>
				</div>
				{#if selected.topic}<p class="mt-2 text-sm font-medium text-accent">{selected.topic}</p>{/if}
				<p class="my-3 max-h-44 overflow-y-auto wrap-anywhere whitespace-pre-wrap">{selected.text || 'Image post'}</p>
				{#if selected.image_url}<p class="mb-2 break-all text-sm text-ink-2">{selected.image_url}</p>{/if}
				<div class="-ml-2 flex flex-wrap items-center gap-1 text-sm">
					<Button variant="ghost" class="px-2" href={`${destination.href}?post=${selected.id}`}><destination.Icon aria-hidden="true" />{destination.label}</Button>
					{#if selected.url?.startsWith('https://')}<Button variant="ghost" class="px-2" href={selected.url} target="_blank" rel="noreferrer">View post<ExternalIcon aria-hidden="true" /></Button>{/if}
				</div>
			</section>
			{#if ready}
				<!-- Discard the previous account's conversation, metrics and approval on post change. -->
				{#key selected.id}{@render children(selected, name(selected), onupdate)}{/key}
			{:else}
				<Notice><Button variant="inline" href={place.href}>Reconnect {place.label}</Button> with the account that published this post.</Notice>
			{/if}
		</div>
	</div>
{/if}
