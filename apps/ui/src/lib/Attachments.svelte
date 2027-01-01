<script lang="ts">
	import { tick, type Snippet } from 'svelte';
	import { ClockIcon, CloseIcon, PictureIcon, PlayIcon, PreviousIcon } from '@davandi/ui/icons';
	import { Button, IconButton, Input } from '@davandi/ui/primitives';
	import { api, type Format, type Picture, type Version } from './api.ts';
	import type { Draft } from './draft.svelte.ts';
	import { MAX_PICTURE, MAX_VIDEO, shrink } from './pictures.ts';
	import { attach, attached, isVideo, mediaUrl, posts, takes } from './posts.svelte.ts';
	import { message } from './state.svelte.ts';

	/** The pictures or the video of a post, and the row of things to add to it. */
	let { draft, format: f, version: v, children }: { draft: Draft; format: Format; version: Version; children?: Snippet } = $props();

	const PICTURES = 'image/jpeg,image/png';
	const VIDEOS = 'video/mp4,video/quicktime';
	const files = $derived(attached(v));
	const video = $derived(isVideo(v.media));
	/** Another picture joins the ones that are there. A video, or the only picture, is changed. */
	const joining = (f: Format, files: Picture[]) => files.length > 0 && !isVideo(files[0]!.media) && f.pictures > 1;
	const local = $derived(takes(f, 'a.jpg') || takes(f, 'a.mp4'));
	const wants = $derived(!takes(f, 'a.jpg') ? 'video' : takes(f, 'a.mp4') ? 'picture or video' : 'picture');
	const accept = $derived(wants === 'video' ? VIDEOS : wants === 'picture' ? PICTURES : `${PICTURES},${VIDEOS}`);
	const joins = $derived(joining(f, files));
	const room = $derived(!joins || files.length < f.pictures);
	const says = $derived(joins ? 'Add another picture' : files.length ? `Change the ${video ? 'video' : 'picture'}` : `Add a ${wants}`);

	let input = $state<HTMLInputElement>();
	let row = $state<HTMLElement>();
	let list = $state<HTMLElement>();
	let covering = $state(false);
	let error = $state('');
	let browsing = $state(false);
	const recent = $derived.by(() => {
		const found = new Set<string>();
		for (const { media } of posts.list.flatMap((p) => p.versions).flatMap(attached)) {
			if (takes(f, media) && !files.some((p) => p.media === media)) found.add(media);
			if (found.size === 24) break;
		}
		return [...found];
	});

	function place(into: Draft, media: string) {
		const [format, there] = [into.format!, attached(into.shown!)];
		const beside = joining(format, there) && !isVideo(media);
		if (beside && there.length >= format.pictures) throw new Error(`${format.platform_name} takes ${format.pictures} pictures, so the others weren't added.`);
		into.edit(attach([...(beside ? there : []), { media }]));
	}

	/**
	 * From the button, the clipboard or a drop. While a long video is on its way, the writer may look
	 * at another platform or open another post. So where it goes is settled before that.
	 */
	export async function add(chosen: File[], cover = false) {
		if (draft.adding || !local || !chosen.length || draft.locked) return;
		const into = draft;
		const to = [into.platform, f.format] as const;
		const [kinds, what] = cover ? [PICTURES, 'picture'] : [accept, wants];
		let begun = !!into.version;
		into.adding = true;
		error = '';
		try {
			for (const file of chosen) {
				if (!kinds.split(',').includes(file.type)) throw new Error(`Add a ${what} here.`);
				const picture = file.type.startsWith('image/');
				if (!picture && file.size > MAX_VIDEO) throw new Error('That video is over 1 GB.');
				const { file: name } = await api.addMedia(picture ? await shrink(file, MAX_PICTURE) : file);
				// Nobody may have looked at that post since, and it can have changed.
				into.follow(posts.list);
				const back = [into.platform, into.format?.format] as const;
				into.pick(...to);
				try {
					// Deleted meanwhile, and a file doesn't bring it back.
					if (begun && !into.version) return;
					if (cover) into.edit({ cover: name });
					else place(into, name);
					begun = true;
				} finally {
					into.pick(...back);
				}
			}
		} catch (e) {
			error = message(e);
		} finally {
			into.adding = false;
			if (input) input.value = '';
		}
	}

	async function choose(cover = false) {
		covering = cover;
		await tick();
		input?.click();
	}
	const change = (i: number, by: Partial<Picture>) => draft.edit(attach(files.map((p, n) => (n === i ? { ...p, ...by } : p))));
	/** The button that was pressed can be gone after this. Then the keyboard goes on from the row below. */
	async function remove(patch: Partial<Version>) {
		draft.edit(patch);
		await tick();
		if (document.activeElement === document.body) row?.querySelector('button')?.focus();
	}
	/** The keyboard stays with the picture, so that it can go up further. */
	async function earlier(i: number) {
		const order = [...files];
		order.splice(i - 1, 2, order[i]!, order[i - 1]!);
		draft.edit(attach(order));
		await tick();
		list?.children[i - 1]?.querySelector<HTMLElement>(i > 1 ? 'button' : 'input')?.focus();
	}
</script>

<input bind:this={input} type="file" class="sr-only" tabindex="-1" aria-label={covering ? 'Choose a thumbnail' : `Choose a ${wants}`} accept={covering ? PICTURES : accept}
	multiple={!covering && f.pictures > 1} onchange={(e) => add([...(e.currentTarget.files ?? [])], covering)} />

{#if files.length}
	<ul bind:this={list} class="space-y-2" role="list">
		{#each files as file, i (i)}
			<li class="flex items-center gap-2.5">
				{#if isVideo(file.media)}
					<!-- svelte-ignore a11y_media_has_caption -->
					<video class="h-16 w-28 shrink-0 rounded-control bg-black object-contain" src={mediaUrl(file.media)} muted preload="metadata"></video>
					<span class="flex-1 text-sm text-ink-2">Your video</span>
				{:else}
					<img class="size-14 shrink-0 rounded-control object-cover" src={mediaUrl(file.media)} alt="" />
					<div class="min-w-0 flex-1">
						<Input label={files.length > 1 ? `Description of picture ${i + 1}` : 'Description of the picture'} placeholder="Describe it for people who can’t see it" maxlength={1000} value={file.alt ?? ''}
							oninput={(e) => change(i, { alt: e.currentTarget.value })} />
					</div>
				{/if}
				{#if i}<IconButton icon={PreviousIcon} class="rotate-90" label={`Move picture ${i + 1} up`} onclick={() => earlier(i)} />
				{:else if files.length > 1}<!-- Keeps the lines equally long --><span class="size-7.5 shrink-0 pointer-coarse:size-11"></span>{/if}
				<IconButton icon={CloseIcon} label={video ? 'Remove the video' : files.length > 1 ? `Remove picture ${i + 1}` : 'Remove the picture'} onclick={() => remove(attach(files.filter((_, n) => n !== i)))} />
			</li>
		{/each}
	</ul>
{/if}

{#if v.cover}
	<div class="flex items-center gap-2.5">
		<img class="h-16 w-28 shrink-0 rounded-control object-cover" src={mediaUrl(v.cover)} alt="" />
		<span class="flex-1 text-sm text-ink-2">Your thumbnail</span>
		<IconButton icon={CloseIcon} label="Remove the thumbnail" onclick={() => remove({ cover: null })} />
	</div>
{/if}

<div bind:this={row} class="-ml-3 flex flex-wrap items-center gap-x-1 empty:hidden">
	{#if local && !draft.locked}
		{#if room}
			<Button variant="ghost" onclick={() => choose()} disabled={draft.adding}>
				{#if wants === 'video'}<PlayIcon aria-hidden="true" />{:else}<PictureIcon aria-hidden="true" />{/if}{draft.adding ? 'Adding…' : says}
			</Button>
		{/if}
		{#if f.cover && video}
			<Button variant="ghost" onclick={() => choose(true)} disabled={draft.adding}><PictureIcon aria-hidden="true" />{v.cover ? 'Change the thumbnail' : 'Add a thumbnail'}</Button>
		{/if}
		{#if recent.length && room}
			<Button variant="ghost" aria-expanded={browsing} onclick={() => (browsing = !browsing)}><ClockIcon aria-hidden="true" />Recent</Button>
		{/if}
	{/if}
	{@render children?.()}
</div>
{#if error}<p class="text-sm text-bad" role="alert">{error}</p>{/if}
{#if browsing && recent.length && !draft.locked && room}
	<div class="flex max-h-44 flex-wrap gap-2 overflow-y-auto rounded-control bg-panel p-2">
		{#each recent as file, i (file)}
			<button type="button" aria-label={`Add recent ${isVideo(file) ? 'video' : 'picture'} ${i + 1}`} disabled={draft.adding} class="rounded-control hover:ring-2 hover:ring-accent"
				onclick={() => { place(draft, file); error = ''; }}>
				{#if isVideo(file)}
					<!-- svelte-ignore a11y_media_has_caption -->
					<video class="size-16 rounded-control bg-black object-cover" src={mediaUrl(file)} muted preload="metadata"></video>
				{:else}
					<img class="size-16 rounded-control object-cover" src={mediaUrl(file)} alt="" loading="lazy" />
				{/if}
			</button>
		{/each}
	</div>
{/if}
