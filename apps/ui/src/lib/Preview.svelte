<script lang="ts">
	import {
		BookmarkIcon, ChartIcon, CommentIcon, HeartIcon, MoreIcon, PictureIcon, PlayIcon, RepostIcon, SendIcon, ReleaseIcon, ThumbIcon
	} from '@davandi/ui/icons';
	import type { Format, Version } from './api.ts';
	import { shortName } from './format.ts';
	import Notes from './Notes.svelte';
	import { attached, isVideo, mediaUrl, posts } from './posts.svelte.ts';
	import Rich from './Rich.svelte';
	import { app } from './state.svelte.ts';

	/** How the post will roughly look on its platform. The layout is the platform's, the words are the writer's. */
	let { version: v, format: f }: { version: Version; format: Format } = $props();

	/** Unknown for X while its app has no credits, because X then doesn't say whose it is. */
	const account = $derived(posts.account(v)?.name.replace(/^your account$/, '') || null);
	const name = $derived(
		f.platform === 'github' ? app.status?.login ?? 'you' : f.platform === 'youtube' ? account ?? app.status?.youtube.channel?.title ?? 'Your channel' : account ?? 'Your name'
	);
	const handle = $derived(name === 'Your name' ? 'yourname' : name.replace(/^@/, ''));
	const comments = $derived(v.comments.slice(0, f.comments).filter((c) => c.trim()));
	const files = $derived(attached(v));
	const tall = $derived(['reel', 'story', 'short'].includes(f.format));
	const empty = $derived(f.format === 'release' ? 'What changed in this version' : 'Your post shows up here while you write.');
</script>

{#snippet face(size = 'size-10')}
	<span class={['flex shrink-0 items-center justify-center rounded-full bg-beat font-semibold text-on-beat', size]} aria-hidden="true">{handle[0]?.toUpperCase()}</span>
{/snippet}

{#snippet media(shape: string, wanted: string)}
	{#if v.media && isVideo(v.media)}
		<!-- svelte-ignore a11y_media_has_caption (the writer's own file, before anyone else sees it) -->
		<video class={['w-full bg-black object-cover', shape]} src={mediaUrl(v.media)} poster={v.cover ? mediaUrl(v.cover) : undefined} controls={!tall} muted loop playsinline preload="metadata"></video>
	{:else if files.length > 1}
		<!-- An odd first one is as wide as the two below it, as most platforms show three. -->
		<div class="grid grid-cols-2 gap-0.5">
			{#each files as file, i (i)}
				<img class={['w-full object-cover', !i && files.length % 2 ? 'col-span-2 aspect-video' : 'aspect-square']} src={mediaUrl(file.media)} alt={file.alt ?? ''} />
			{/each}
		</div>
	{:else if v.media}
		<img class={['w-full object-cover', shape]} src={mediaUrl(v.media)} alt="" />
	{:else}
		<div class={['flex w-full flex-col items-center justify-center gap-2 bg-fill text-ink-3', shape]}>
			{#if wanted === 'video'}<PlayIcon class="size-6" aria-hidden="true" />{:else}<PictureIcon class="size-6" aria-hidden="true" />{/if}
			<span class="px-6 text-center text-sm break-all">{wanted === 'video' ? 'Your video' : wanted === 'either' ? 'Your picture or video' : v.image_url || 'Your picture'}</span>
		</div>
	{/if}
{/snippet}

{#snippet words(fold?: number, color = 'var(--accent)', more = 'more')}
	{#if v.text.trim()}<Rich text={v.text} {fold} {color} {more} />{:else}<span class="text-ink-3">{empty}</span>{/if}
{/snippet}

<div class="sheet overflow-hidden rounded-large bg-raised shadow-float" data-preview="{f.platform} {f.format}">
	{#if f.platform === 'linkedin' || (f.platform === 'facebook' && !tall)}
		{const linkedin = $derived(f.platform === 'linkedin')}
		{const color = $derived(`var(--${f.platform})`)}
		<div class="p-4 pb-3">
			<div class="flex items-center gap-2.5">
				{@render face('size-12')}
				<div class="min-w-0 flex-1 leading-tight">
					<p class="truncate font-semibold">{name}</p>
					{#if linkedin}<p class="text-sm text-ink-3">Your headline</p>{/if}
					<p class="text-sm text-ink-3">Now</p>
				</div>
				<MoreIcon class="self-start text-ink-3" aria-hidden="true" />
			</div>
			<p class="mt-3">{@render words(linkedin ? 210 : 477, color, linkedin ? 'more' : 'See more')}</p>
		</div>
		{#if v.media}{@render media('max-h-96', 'picture')}{/if}
		<div class="flex px-2 py-1.5 text-sm font-medium text-ink-2" aria-hidden="true">
			{#each linkedin ? [[ThumbIcon, 'Like'], [CommentIcon, 'Comment'], [RepostIcon, 'Repost'], [SendIcon, 'Send']] as const : [[ThumbIcon, 'Like'], [CommentIcon, 'Comment'], [SendIcon, 'Share']] as const as [Icon, label] (label)}
				<span class={['flex flex-1 items-center justify-center py-1.5', linkedin ? 'flex-col gap-0.5' : 'gap-1.5']}><Icon />{label}</span>
			{/each}
		</div>
		{#each comments as c, i (i)}
			<div class="flex gap-2 px-4 pb-3">
				{@render face('size-8 text-sm')}
				<div class="min-w-0 flex-1 rounded-control bg-fill px-3 py-2">
					<p class="text-sm font-semibold">{name}</p>
					<Rich text={c} {color} />
				</div>
			</div>
		{/each}
	{:else if f.platform === 'threads'}
		<!-- Its comments are the writer's own replies, so they hang on one line under the post. -->
		{#each [null, ...comments] as c, i (i)}
			{const last = $derived(i === comments.length)}
			<div class="grid grid-cols-[2.25rem_minmax(0,1fr)] gap-x-3 px-4 pt-4 last:pb-4">
				<div class="flex flex-col items-center gap-1.5">
					{@render face('size-9')}
					{#if !last}<span class="-mb-3 w-0.5 flex-1 rounded-full bg-fill"></span>{/if}
				</div>
				<div class="min-w-0">
					<p class="flex items-center gap-2 leading-snug"><span class="truncate font-semibold">{handle}</span><span class="text-ink-3">now</span><MoreIcon class="ml-auto text-ink-3" aria-hidden="true" /></p>
					{#if c === null && v.topic}<p class="break-words text-sm font-medium text-accent">{v.topic}</p>{/if}
					{#if c !== null}<Rich text={c} color="var(--linkedin)" />{:else if v.text || !v.image_url}<p>{@render words()}</p>{/if}
					{#if c === null && v.image_url}
						<p class="mt-2 flex gap-2 rounded-control bg-fill p-3 text-sm text-ink-2"><PictureIcon class="size-4 shrink-0" aria-label="Image URL" /><span class="break-all">{v.image_url}</span></p>
					{/if}
					{#if c === null && v.media}<div class="mt-2.5 overflow-hidden rounded-control">{@render media('max-h-80', 'picture')}</div>{/if}
					<div class="mt-2.5 flex gap-4.5 text-ink-2" aria-hidden="true"><HeartIcon /><CommentIcon /><RepostIcon /><SendIcon /></div>
				</div>
			</div>
		{/each}
	{:else if f.platform === 'x' || f.platform === 'bluesky'}
		<!-- The same here: both show the writer's own replies as one thread. -->
		{#each [null, ...comments] as c, i (i)}
			{const last = $derived(i === comments.length)}
			<div class="grid grid-cols-[2.5rem_minmax(0,1fr)] gap-x-2.5 px-4 pt-3 last:pb-3">
				<div class="flex flex-col items-center gap-1">
					{@render face()}
					{#if !last}<span class="-mb-2 w-0.5 flex-1 bg-fill"></span>{/if}
				</div>
				<div class="min-w-0">
					<p class="flex items-center gap-1 leading-snug"><span class="max-w-1/2 shrink-0 truncate font-bold">{handle.split('.')[0]}</span><span class="truncate text-ink-3">@{handle}</span><span class="shrink-0 text-ink-3">· now</span><MoreIcon class="ml-auto shrink-0 text-ink-3" aria-hidden="true" /></p>
					<p>{#if c === null}{@render words(undefined, 'var(--linkedin)')}{:else}<Rich text={c} color="var(--linkedin)" />{/if}</p>
					{#if c === null && v.media}<div class="mt-2.5 overflow-hidden rounded-control">{@render media('max-h-80', 'picture')}</div>{/if}
					<div class="mt-2.5 flex max-w-64 justify-between text-ink-3 [&_svg]:size-4" aria-hidden="true"><CommentIcon /><RepostIcon /><HeartIcon />{#if f.platform === 'x'}<ChartIcon />{/if}<BookmarkIcon /></div>
				</div>
			</div>
		{/each}
	{:else if tall}
		<div class="relative mx-auto text-white">
			{@render media('aspect-9/16', f.media === 'needs_either' ? 'either' : 'video')}
			<div class={['pointer-events-none absolute inset-0 flex flex-col p-4', v.media ? 'bg-linear-to-b from-black/35 via-transparent to-black/65' : 'text-ink']}>
				{#if f.format === 'story'}
					<span class="mb-3 h-0.5 rounded-full bg-current opacity-60"></span>
					<p class="flex items-center gap-2 font-semibold">{@render face('size-8 text-sm')}<span class="truncate">{handle}</span><span class="font-normal opacity-70">now</span></p>
				{:else}
					<div class="mt-auto flex items-end gap-3">
						<div class="min-w-0 flex-1">
							<p class="flex items-center gap-2 font-semibold">{@render face('size-8 text-sm')}<span class="truncate">{handle}</span></p>
							<p class="mt-2 line-clamp-2 wrap-anywhere">{(f.platform === 'youtube' ? v.title : v.text).trim() || (f.platform === 'youtube' ? 'Your title' : 'Your caption')}</p>
						</div>
						<div class="flex flex-col items-center gap-5 pb-1 [&_svg]:size-6" aria-hidden="true">
							{#if f.platform === 'instagram'}<HeartIcon />{:else}<ThumbIcon />{/if}<CommentIcon /><SendIcon />
						</div>
					</div>
				{/if}
			</div>
		</div>
		{#if comments.length}<div class="space-y-3 p-4">{@render plainComments()}</div>{/if}
	{:else if f.platform === 'instagram'}
		<p class="flex items-center gap-2.5 px-3.5 py-3 font-semibold">{@render face('size-8 text-sm')}<span class="min-w-0 flex-1 truncate">{handle}</span><MoreIcon class="text-ink-3" aria-hidden="true" /></p>
		{@render media('aspect-4/5', 'picture')}
		<div class="flex gap-4 px-3.5 pt-3 [&_svg]:size-5.5" aria-hidden="true"><HeartIcon /><CommentIcon /><SendIcon /><BookmarkIcon class="ml-auto" /></div>
		<div class="space-y-1.5 px-3.5 pt-2.5 pb-4">
			<p><span class="font-semibold">{handle}</span> {@render words(125, 'var(--linkedin)')}</p>
			{#each comments as c, i (i)}<p><span class="font-semibold">{handle}</span> <Rich text={c} color="var(--linkedin)" /></p>{/each}
		</div>
	{:else if f.platform === 'youtube'}
		{@render media('aspect-video', 'video')}
		<div class="space-y-3.5 p-4">
			<h3 class="text-lg font-semibold wrap-anywhere">{v.title.trim() || 'Your title'}</h3>
			<p class="flex items-center gap-2.5">{@render face('size-9')}<span class="min-w-0 flex-1 truncate font-medium">{name}</span><span class="rounded-full bg-ink px-3.5 py-1.5 text-sm font-medium text-raised" aria-hidden="true">Subscribe</span></p>
			<p class="rounded-control bg-fill px-3 py-2.5">{@render words(160, 'var(--linkedin)', 'more')}</p>
			{@render plainComments()}
		</div>
	{:else}
		<div class="p-5">
			<p class="text-sm text-ink-2">{v.repo ? `${v.repo} · Releases` : 'Your repo · Releases'}</p>
			<h3 class="mt-3 text-xl font-semibold wrap-anywhere">{v.title.trim() || (v.repo ? shortName(v.repo) : 'Your title')}</h3>
			<p class="mt-2 mb-4 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-sm text-ink-2">
				{@render face('size-5 text-[0.65rem]')}<span>{name} released this now</span>
				<span class="flex items-center gap-1"><ReleaseIcon class="size-3.5" aria-hidden="true" />{v.tag.trim() || 'v1.0'}</span>
			</p>
			{#if v.text.trim()}<Notes text={v.text} />{:else}<p class="text-ink-3">{empty}</p>{/if}
		</div>
	{/if}
</div>

{#snippet plainComments()}
	{#each comments as c, i (i)}
		<div class="flex gap-2.5">
			{@render face('size-7 text-sm')}
			<p class="min-w-0"><span class="mr-1.5 text-sm font-medium">{handle}</span><Rich text={c} color="var(--linkedin)" /></p>
		</div>
	{/each}
{/snippet}
