<script lang="ts">
	import { BookmarkIcon } from '@davandi/ui/icons';
	import { Button, Input, Modal, TextArea } from '@davandi/ui/primitives';
	import { call, send } from './api.ts';
	import type { Draft } from './draft.svelte.ts';
	import { posts } from './posts.svelte.ts';
	import { message } from './state.svelte.ts';

	/** Texts to use again, each kept for one account. */
	let { draft }: { draft: Draft } = $props();
	const v = $derived(draft.shown);
	const account = $derived(v?.account ?? '');
	const choices = $derived(posts.accounts(draft.platform).filter((a) => a.key));
	type Snippet = { platform: string; account: string; name: string; text: string };
	let snippets = $state.raw<Snippet[]>([]);
	let removing = $state.raw<Snippet>();
	let showing = $state(false);
	let working = $state(false);
	let error = $state('');
	let name = $state('');
	let text = $state('');

	async function run(action: () => Promise<void>) {
		if (working) return;
		error = '';
		working = true;
		try {
			await action();
		} catch (e) {
			error = message(e);
		} finally {
			working = false;
		}
	}

	function openSnippets() {
		name = '';
		text = '';
		removing = undefined;
		snippets = [];
		showing = true;
		void run(async () => { snippets = await call<Snippet[]>('/snippets'); });
	}

	function save() {
		const item = { name, text, account, platform: draft.platform };
		void run(async () => {
			const saved = await call<Snippet>('/snippets', send('POST', item));
			snippets = [...snippets, saved];
			name = '';
			text = '';
		});
	}

	function remove(item: Snippet) {
		if (removing !== item) {
			removing = item;
			return;
		}
		void run(async () => {
			await call('/snippets', send('DELETE', item));
			snippets = snippets.filter((s) => s !== item);
			removing = undefined;
		});
	}
</script>

{#if !draft.locked && (account || !choices.length)}
	<Button variant="ghost" disabled={working} onclick={openSnippets}><BookmarkIcon aria-hidden="true" />Snippets</Button>
{/if}

<Modal bind:open={showing} title="Snippets">
	<div class="space-y-3">
		<p class="text-sm text-ink-2">{posts.account(v!)?.name || draft.format?.platform_name} · Choose a snippet to append to your draft.</p>
		<div class="max-h-52 space-y-3 overflow-y-auto empty:hidden">
			{#each snippets.filter((s) => s.platform === draft.platform && s.account === account) as item (item.name)}
				<div class="flex items-center gap-2">
					<button class="min-w-0 flex-1 rounded-control bg-fill p-2 text-left hover:bg-hover" disabled={working || draft.locked}
						onclick={() => {
							draft.edit({ text: [v?.text, item.text].filter(Boolean).join('\n\n') });
							showing = false;
						}}>
						<span class="block truncate font-medium">{item.name}</span>
						<span class="line-clamp-3 text-sm whitespace-pre-wrap wrap-anywhere text-ink-2">{item.text}</span>
					</button>
					<Button variant="inline" disabled={working} onclick={() => remove(item)}>{removing === item ? 'Confirm removal' : 'Remove'}</Button>
				</div>
			{/each}
		</div>
		<Input label="Snippet name" placeholder="Snippet name" maxlength={60} bind:value={name} />
		<TextArea label="Snippet text" placeholder="Text to reuse" value={text} max={4000} rows={3} oninput={(value) => text = value} />
		{#if error}<p role="alert" class="text-sm text-bad">{error}</p>{/if}
	</div>
	{#snippet actions()}
		{#if v?.text}<Button variant="ghost" onclick={() => text = v?.text ?? ''}>Use draft text</Button>{/if}
		<Button variant="main" disabled={working || !name.trim() || !text.trim() || text.length > 4000} onclick={save}>Save snippet</Button>
	{/snippet}
</Modal>
