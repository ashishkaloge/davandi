<script lang="ts">
	import { RefreshIcon } from '@davandi/ui/icons';
	import { Button, Modal } from '@davandi/ui/primitives';
	import { posts } from './posts.svelte.ts';
	import type { Published } from './social.ts';

	let { post, inbox = false, busy, checked, oncheck }: {
		post: Published;
		inbox?: boolean;
		busy: boolean;
		checked: boolean;
		oncheck: (confirmed: boolean) => void;
	} = $props();
	let open = $state(false);
	const label = $derived(inbox ? (checked ? 'Refresh replies' : 'Check replies') : (checked ? 'Update numbers' : 'Check numbers'));
</script>

<Button variant={checked ? 'plain' : 'main'} disabled={busy} onclick={() => post.platform === 'x' ? open = true : oncheck(false)}>
	<RefreshIcon class={busy ? 'motion-safe:animate-spin' : ''} aria-hidden="true" />{label}
</Button>
{#if post.platform === 'x'}
	<Modal bind:open title="Use X API credits?">
		<p class="mb-2 font-semibold wrap-anywhere">X · {posts.account(post)?.name}</p>
		<p>X charges your connected developer app per result. This check requests
			{inbox ? 'up to 10 recent replies and their authors (about $0.15 for all 10)' : 'metrics for one post (about $0.005)'}.
			Your actual cost depends on <a class="underline" href="https://docs.x.com/x-api/getting-started/pricing" target="_blank" rel="noreferrer">X pricing</a>.
		</p>
		<p class="mt-3 line-clamp-3 wrap-anywhere text-ink-2">{post.text}</p>
		{#snippet actions()}
			<Button onclick={() => open = false}>Cancel</Button>
			<Button variant="main" disabled={busy} onclick={() => { if (open) { open = false; oncheck(true); } }}>Check once</Button>
		{/snippet}
	</Modal>
{/if}
