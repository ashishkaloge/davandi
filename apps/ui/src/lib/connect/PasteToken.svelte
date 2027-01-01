<script lang="ts">
	import { Button, Input } from '@davandi/ui/primitives';
	import { api } from '../api.ts';
	import { PLATFORMS, type PlatformId } from '../places.ts';
	import { posts } from '../posts.svelte.ts';
	import { app, message } from '../state.svelte.ts';

	interface Props {
		platform: PlatformId;
		/** What is pasted, where it isn't called a token */
		label?: string;
		placeholder: string;
		/** Asks for the account's name too */
		name?: { label: string; placeholder: string };
		/** The Page to post as */
		organization?: string;
		ready?: boolean;
		onconnected?: () => void;
	}
	/** The last step of a card for a platform that works with something pasted. */
	let { platform, label, placeholder, name, organization, ready = true, onconnected }: Props = $props();
	let user = $state('');
	let token = $state('');
	let error = $state('');
	let busy = $state(false);
	const complete = $derived(ready && !!token.trim() && (!name || !!user.trim()));

	async function connect(e: SubmitEvent) {
		e.preventDefault();
		if (busy || !complete) return;
		busy = true;
		error = '';
		try {
			await api.connect(platform, token, name && user, organization);
			token = '';
			await posts.read();
			onconnected?.();
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

{#if app.status?.can_save_key}
	<form class="mt-2.5 space-y-2" onsubmit={connect}>
		{#if name}<Input {...name} autocomplete="off" autocapitalize="none" spellcheck="false" bind:value={user} />{/if}
		<div class="grid grid-cols-[minmax(0,1fr)_auto] gap-2">
			<Input label={label ?? `${PLATFORMS[platform].label} token`} type="password" autocomplete="off" spellcheck="false" {placeholder} bind:value={token} {error} />
			<Button type="submit" disabled={busy || !complete}>{busy ? 'Checking…' : 'Connect'}</Button>
		</div>
	</form>
{:else}
	<p class="mt-2 text-sm text-ink-2">This works only on a Mac so far.</p>
{/if}
