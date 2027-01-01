<script lang="ts">
	import { CheckIcon, ExternalIcon } from '@davandi/ui/icons';
	import { Button, Input, Steps } from '@davandi/ui/primitives';
	import { api } from './api.ts';
	import { app, message } from './state.svelte.ts';

	let { onconnected }: { onconnected?: () => void } = $props();

	/** GitHub fills its form in from this address. Which repos to include is always the user's pick. */
	const NEW_KEY =
		'https://github.com/settings/personal-access-tokens/new?' +
		new URLSearchParams({
			name: 'Davandi',
			description: 'Lets Davandi read repo numbers',
			expires_in: '366',
			administration: 'read',
			contents: 'read',
			issues: 'read'
		});

	let key = $state('');
	let error = $state('');
	let busy = $state(false);

	async function connect(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = '';
		try {
			await api.saveKey(key);
			key = '';
			onconnected?.();
			await app.refresh();
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

{#snippet createKey()}
	<Button variant="main" class="-mt-1.5 w-full" href={NEW_KEY} target="_blank" rel="noreferrer">
		Create a key on GitHub <ExternalIcon aria-hidden="true" />
	</Button>
{/snippet}

{#snippet permissions()}
	<div>
		<p>Pick the repos to track, and check that these three say <strong class="font-semibold">Read-only</strong>.</p>
		<ul class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-ink-2">
			{#each ['Administration', 'Contents', 'Issues'] as name (name)}
				<li class="flex items-center gap-1.5"><CheckIcon class="size-3.5 text-accent" aria-hidden="true" />{name}</li>
			{/each}
		</ul>
	</div>
{/snippet}

{#snippet saveKey()}
	<div>
		<p>Paste the key.</p>
		{#if app.status?.can_save_key}
			<form class="mt-2.5 grid grid-cols-[minmax(0,1fr)_auto] gap-2" onsubmit={connect}>
				<Input label="GitHub key" type="password" autocomplete="off" spellcheck="false" placeholder="github_pat_…" bind:value={key} {error} />
				<Button type="submit" disabled={busy || !key.trim()}>{busy ? 'Checking…' : 'Connect'}</Button>
			</form>
			<p class="mt-2 text-sm text-ink-3">It stays in your Mac's Keychain.</p>
		{:else}
			<p class="mt-2 text-sm text-ink-2">On this system, start Davandi with the key in <code>DAVANDI_GITHUB_KEY</code>.</p>
		{/if}
	</div>
{/snippet}

<Steps steps={[createKey, permissions, saveKey]} />
