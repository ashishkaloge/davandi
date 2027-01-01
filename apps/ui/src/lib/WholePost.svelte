<script lang="ts">
	import type { Format, Written } from './api.ts';
	import { attached, isVideo, mediaUrl, VISIBLE } from './posts.svelte.ts';

	/** Everything that goes out with a post, word for word. Each place that asks for a yes shows this. */
	let { post: v, format }: { post: Written; format: Format | undefined } = $props();
	const files = $derived(attached(v));
	const visible = $derived(VISIBLE.find((o) => o.value === v.visibility));
	const NTH = ['First', 'Second', 'Third'];
</script>

{#snippet said(name: string, what: string)}
	<p class="text-sm text-ink-2">{name} · {what}</p>
{/snippet}

<div class="space-y-3 wrap-anywhere">
	{#if v.title.trim()}<p class="font-semibold">{v.title}</p>{/if}
	{#if v.text.trim()}<p class="whitespace-pre-wrap">{v.text}</p>{/if}
	{#if v.topic}{@render said('Topic', v.topic)}{/if}
	{#if v.image_url}
		<p class="text-sm text-ink-2">
			Public picture ·
			{#if v.image_url.startsWith('https://')}<a class="underline underline-offset-3 hover:text-ink" href={v.image_url} target="_blank" rel="noreferrer">{v.image_url}</a>
			{:else}{v.image_url}{/if}
		</p>
		{#if v.alt}{@render said('Its description', v.alt)}{/if}
	{/if}
	{#if files.length}
		<div class="flex flex-wrap gap-3">
			{#each files as file, i (i)}
				<figure class={files.length > 1 ? 'w-36' : 'max-w-full'}>
					{#if isVideo(file.media)}
						<!-- svelte-ignore a11y_media_has_caption -->
						<video class="max-h-64 max-w-full rounded-control" src={mediaUrl(file.media)} controls preload="metadata"></video>
					{:else}
						<!-- Never cropped, because the yes is for the whole picture. -->
						<a class={files.length > 1 ? 'block' : 'inline-block'} href={mediaUrl(file.media)} target="_blank" rel="noreferrer" title="Open it in full size">
							<img class={['rounded-control', files.length > 1 ? 'aspect-square w-full bg-fill object-contain' : 'max-h-64']} src={mediaUrl(file.media)} alt={file.alt || 'Goes out with this post'} />
						</a>
						<figcaption class="mt-1 text-sm text-ink-3">{file.alt || 'No description'}</figcaption>
					{/if}
				</figure>
			{/each}
		</div>
	{/if}
	{#if v.cover}
		<figure>
			<img class="max-h-32 rounded-control" src={mediaUrl(v.cover)} alt="Stands for the video" />
			<figcaption class="mt-1 text-sm text-ink-3">Thumbnail</figcaption>
		</figure>
	{/if}
	{#if format?.audience}
		{@render said(visible?.label ?? 'Nobody chose who can see it', visible?.note ?? 'Edit the video and choose.')}
		{#if v.made_for_kids == null}{@render said('Nobody said whether it’s made for children', 'Edit the video and answer.')}
		{:else if v.made_for_kids}{@render said('Made for children', 'YouTube turns off comments and personalised ads.')}
		{:else}{@render said('Not made for children', 'as YouTube asks for each video')}{/if}
	{/if}
	{#each v.comments as comment, i (i)}
		{#if comment.trim()}<p class="whitespace-pre-wrap text-ink-2"><span class="block text-sm text-ink-3">{NTH[i] ?? 'Next'} comment</span>{comment}</p>{/if}
	{/each}
</div>
