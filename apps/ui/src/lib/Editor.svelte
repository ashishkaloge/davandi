<script lang="ts">
	import { tick } from 'svelte';
	import { CommentIcon } from '@davandi/ui/icons';
	import { Button, Input, Segmented, Select, TextArea } from '@davandi/ui/primitives';
	import type { Visibility } from './api.ts';
	import Attachments from './Attachments.svelte';
	import { COUNT } from './count.ts';
	import Destinations from './Destinations.svelte';
	import type { Draft } from './draft.svelte.ts';
	import { shortName } from './format.ts';
	import { isVideo, posts, VISIBLE } from './posts.svelte.ts';
	import Snippets from './Snippets.svelte';
	import { app } from './state.svelte.ts';

	let { draft }: { draft: Draft } = $props();
	const f = $derived(draft.format);
	const v = $derived(draft.shown);
	const formats = $derived(posts.formats(draft.platform).filter((o) => o.shown || o === f));
	const repos = $derived(app.repos.filter((r) => r.visible));

	let commentFields = $state<Record<string, number>>({});
	let editor = $state<HTMLFieldSetElement>();
	async function addComment(key: string, next: number) {
		commentFields[key] = next;
		await tick();
		editor?.querySelector<HTMLTextAreaElement>('textarea[data-comment="' + next + '"]')?.focus();
	}

	const NTH = ['First', 'Second', 'Third'];
	const KIDS: { value: '' | 'yes' | 'no'; label: string }[] = [{ value: 'yes', label: 'Yes' }, { value: 'no', label: 'No' }];
	const TEXT: Record<string, string> = { github: 'Release notes', youtube: 'Description', instagram: 'Caption' };
	const label = $derived(TEXT[draft.platform] ?? (f?.needs_text === false ? 'Caption' : 'Post'));

	let attachments = $state<Attachments>();
	/** A picture from the clipboard joins the post. Text goes where the cursor is, as always. */
	function paste(e: ClipboardEvent) {
		const { files, types } = e.clipboardData!;
		if (!files.length || types.includes('text/plain')) return;
		e.preventDefault();
		void attachments?.add([...files]);
	}
	const over = (e: DragEvent) => e.dataTransfer?.types.includes('Files') && e.preventDefault();
	function drop(e: DragEvent) {
		if (!e.dataTransfer?.files.length) return;
		e.preventDefault();
		void attachments?.add([...e.dataTransfer.files]);
	}
</script>

{#if f && v}
	{const count = $derived(COUNT[f.count])}
	{const key = $derived(`${f.platform} ${f.format}`)}
	<!-- One that the platform doesn't take still shows, because it has to go before the post can. -->
	{const written = $derived(v.comments.findLastIndex((c) => c.trim()) + 1)}
	{const visible = $derived(Math.max(written, Math.min(f.comments, Math.max(v.comments.length, commentFields[key] ?? 0))))}
	<div id="compose" class="scroll-mt-3 space-y-4">
		<Destinations {draft} source={v} format={f} />
		{#if formats.length > 1}
			<Segmented label="Format" options={formats.map((o) => ({ value: o.format, label: o.name }))} value={f.format} onchange={(o) => draft.pick(draft.platform, o)} />
		{/if}
		<fieldset bind:this={editor} class="min-w-0 space-y-4" disabled={draft.locked} onpaste={paste} ondragover={over} ondrop={drop}>
			<legend class="sr-only">{posts.name(f)}</legend>
			{#if f.repo}
				<div class="flex flex-wrap items-center gap-2">
					{#if repos.length}
						<div class="rounded-control bg-fill">
							<Select
								label="Repo"
								options={[{ value: '', label: 'Choose a repo' }, ...repos.map((r) => ({ value: r.name, label: shortName(r.name) }))]}
								value={v.repo}
								onchange={(repo) => draft.edit({ repo })}
							/>
						</div>
					{:else}
						<div class="min-w-48 flex-1"><Input label="Repo" placeholder="owner/name" value={v.repo} oninput={(e) => draft.edit({ repo: e.currentTarget.value.trim() })} /></div>
					{/if}
					<div class="w-32"><Input label="Tag" placeholder="v1.0" value={v.tag} oninput={(e) => draft.edit({ tag: e.currentTarget.value.trim() })} /></div>
				</div>
			{/if}
			{#if f.title}
				<TextArea label="Title" value={v.title} max={f.title} count={COUNT.units} rows={1} oninput={(title) => draft.edit({ title: title.replace(/\n/g, ' ') })} />
			{/if}
			{#if f.text}
				<TextArea label={label} value={v.text} max={f.text} {count} rows={6} class="min-h-42" placeholder="Write here or ask your agent for a draft." oninput={(text) => draft.edit({ text })} />
			{/if}
			{#if f.fetches !== 'nothing' && !v.image_url && draft.versions.some((o) => o.media && !isVideo(o.media))}
				<p class="text-sm text-warn">
					{f.platform_name} can’t take a picture from your Mac. {f.media === 'needs_picture' ? 'Give it the public address of one.' : 'This goes out without one, unless you give it a public address.'}
				</p>
			{/if}
			{#if f.media === 'needs_picture' && f.fetches !== 'nothing'}
				{@render address()}
			{:else if f.topic || f.fetches !== 'nothing'}
				<details class="text-sm" open={!!(v.topic || v.image_url)}>
					<summary class="cursor-pointer font-medium text-ink-2">Topic and picture</summary>
					<div class="mt-3 space-y-2">
						{#if f.topic}<Input label="Topic" placeholder="One topic" maxlength={50} value={v.topic ?? ''} oninput={(e) => draft.edit({ topic: e.currentTarget.value })} />{/if}
						{@render address()}
					</div>
				</details>
			{/if}
			<Attachments bind:this={attachments} {draft} format={f} version={v}>
				{#if f.text}<Snippets {draft} />{/if}
				{#if visible < f.comments && !draft.locked}
					<Button variant="ghost" onclick={() => addComment(key, visible + 1)}><CommentIcon aria-hidden="true" />{visible ? 'Add another comment' : 'Add a comment'}</Button>
				{/if}
			</Attachments>
			{#if f.audience}
				{const chosen = $derived(VISIBLE.find((o) => o.value === v.visibility))}
				<div class="space-y-3 rounded-control bg-panel px-3.5 py-3">
					<div>
						<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
							<span class="font-medium">Who can see it</span>
							<Segmented label="Who can see it" options={[...VISIBLE]} value={(v.visibility || '') as Visibility} onchange={(visibility) => draft.edit({ visibility })} />
						</div>
						<p class="text-sm text-ink-3">{chosen?.note ?? 'Choose one before you schedule the video.'}</p>
					</div>
					<div>
						<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
							<span class="font-medium">Made for children</span>
							<Segmented label="Made for children" options={KIDS} value={v.made_for_kids == null ? '' : v.made_for_kids ? 'yes' : 'no'} onchange={(said) => draft.edit({ made_for_kids: said === 'yes' })} />
						</div>
						<p class="text-sm text-ink-3">YouTube asks this for every video. With a yes it turns off comments and personalised ads.</p>
					</div>
				</div>
			{/if}
			{#each { length: visible } as _, i (i)}
				<TextArea data-comment={i + 1} label="{NTH[i] ?? 'Next'} comment" value={v.comments[i] ?? ''} max={i < f.comments ? f.comment : undefined} {count} rows={2} class="min-h-15" oninput={(c) => draft.comment(i, c)} />
				{#if i >= f.comments}<p class="text-sm text-warn">Davandi can’t add {f.comments ? 'this one' : 'comments'} on {f.platform_name}. Empty it before you schedule.</p>{/if}
			{/each}
		</fieldset>
	</div>

	{#snippet address()}
		<div class="space-y-2">
			<Input label="Public picture address" placeholder="https://example.com/photo.jpg" value={v.image_url ?? ''} oninput={(e) => draft.edit({ image_url: e.currentTarget.value.trim() })} />
			{#if v.image_url}
				<Input label="Description of the picture" placeholder="Describe it for people who can’t see it" maxlength={1000} value={v.alt ?? ''} oninput={(e) => draft.edit({ alt: e.currentTarget.value })} />
			{/if}
			<p class="text-sm text-ink-3">{f.platform_name} gets the picture from there when the post goes out. Use a public {f.fetches === 'jpegs' ? 'JPEG ' : ''}address that stays, without a login.
				{#if f.fetches === 'jpegs'}It can have up to 8 MB and be from 4:5 upright to 1.91:1 wide. Crop an upright photo from a phone first.{/if}</p>
		</div>
	{/snippet}
{/if}
