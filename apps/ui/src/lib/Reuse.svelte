<script lang="ts">
	import { CopyIcon } from '@davandi/ui/icons';
	import { Button, Modal } from '@davandi/ui/primitives';
	import { call, send, type Post } from './api.ts';
	import type { Draft } from './draft.svelte.ts';
	import { posts } from './posts.svelte.ts';
	import { message } from './state.svelte.ts';

	/** New drafts from a post, also from one that is already out. */
	let { draft, oncreated }: { draft: Draft; oncreated: (list: Post[]) => void } = $props();
	const v = $derived(draft.shown);
	const account = $derived(v?.account ?? '');
	const choices = $derived(posts.accounts(draft.platform).filter((a) => a.key));
	const canCopy = $derived(v?.id && !['sending', 'failed', 'partly'].includes(v.status));
	let copying = $state(false);
	let working = $state(false);
	let error = $state('');
	let copies = $state(1);
	let selected = $state<string[]>([]);
	let revision = $state(0);
	const total = $derived(copies * (choices.length ? selected.length : 1));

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

	function startCopy() {
		selected = choices.some((a) => a.key === account) ? [account] : [];
		copies = 1;
		error = '';
		revision = draft.savedRevision;
		copying = true;
	}

	function create() {
		if (!v || !canCopy || draft.dirty || draft.saving) return;
		const request = { version_id: v.id, revision, accounts: choices.length ? selected : undefined, copies };
		void run(async () => {
			const list = await call<Post[]>('/reuse_post', send('POST', request));
			if (copying && !draft.dirty && !draft.saving) oncreated(list);
			else await posts.read();
			copying = false;
		});
	}
</script>

{#if canCopy}
	<Button variant="ghost" disabled={draft.dirty || draft.saving || working || draft.clash} onclick={startCopy}><CopyIcon aria-hidden="true" />Reuse post</Button>
{/if}

<Modal bind:open={copying} title="Reuse post">
	<div class="space-y-4">
		<p class="line-clamp-3 wrap-anywhere">{v?.title || v?.text || posts.name(v!)}</p>
		{#if choices.length}
			<fieldset class="space-y-2">
				<legend class="mb-2 text-sm text-ink-2">Make drafts for</legend>
				{#each choices as target (target.key)}
					<label class="flex items-center gap-2">
						<input type="checkbox" class="size-4 accent-accent" value={target.key} bind:group={selected} />
						{target.name}
					</label>
				{/each}
			</fieldset>
		{/if}
		<label class="flex items-center justify-between gap-3">
			Copies per account
			<input type="number" class="h-9 w-18 rounded-control bg-fill px-2" min="1" max="12" bind:value={copies} />
		</label>
		<p class="text-sm text-ink-2">Each copy needs its own time and approval. Make up to 12 at once.</p>
		{#if error}<p role="alert" class="text-sm text-bad">{error}</p>{/if}
	</div>
	{#snippet actions()}
		<Button onclick={() => copying = false}>Cancel</Button>
		<Button variant="main" disabled={working || !Number.isInteger(copies) || total < 1 || total > 12 || !canCopy} onclick={create}>
			{total > 1 ? 'Create ' + total + ' drafts' : 'Create draft'}
		</Button>
	{/snippet}
</Modal>
