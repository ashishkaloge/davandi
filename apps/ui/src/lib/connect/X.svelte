<script lang="ts">
	import { page } from '$app/state';
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Command, Input, Notice, Steps } from '@davandi/ui/primitives';
	import { api } from '../api.ts';
	import { app, message } from '../state.svelte.ts';
	import { signInProblem } from './came-back.ts';

	let { again = false }: { again?: boolean } = $props();
	/** X wants exactly the address that Davandi sends along. */
	const callback = $derived(`http://127.0.0.1:${page.url.port || '4747'}/callback/x`);
	let client = $state('');
	let error = $state('');
	let busy = $state(false);
	const problem = $derived(signInProblem('X', "X didn't finish the sign-in. Check that the app is a Native App and that its callback address is exactly the one below."));

	async function signIn(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = '';
		try {
			location.assign((await api.signIn('x', { client })).url);
		} catch (e) {
			error = message(e);
			busy = false;
		}
	}
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://console.x.com" target="_blank" rel="noreferrer">Create your X app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">
			Add credits there too. X charges you for each post, and much more for one with a link.
			<a class="text-accent underline-offset-3 hover:underline" href="https://docs.x.com/x-api/getting-started/pricing" target="_blank" rel="noreferrer">See X's prices</a>
		</p>
	</div>
{/snippet}

{#snippet settings()}
	<div>
		<p>In the app's authentication settings, choose <strong class="font-semibold">Read and write</strong> and <strong class="font-semibold">Native App</strong>, and add this callback address:</p>
		<div class="mt-2"><Command label="the callback address" text={callback} /></div>
	</div>
{/snippet}

{#snippet connect()}
	<div>
		<p>Paste the app's <strong class="font-semibold">Client ID</strong>, and sign in.</p>
		{#if app.status?.can_save_key}
			<form class="mt-2.5 grid grid-cols-[minmax(0,1fr)_auto] gap-2" onsubmit={signIn}>
				<Input label="Client ID" autocomplete="off" spellcheck="false" placeholder="Client ID" bind:value={client} {error} />
				<Button type="submit" disabled={busy || !client.trim()}>{busy ? 'Opening X…' : 'Sign in'}</Button>
			</form>
		{:else}
			<p class="mt-2 text-sm text-ink-2">This works only on a Mac so far.</p>
		{/if}
	</div>
{/snippet}

{#if problem}<div class="mb-5"><Notice>{problem}</Notice></div>{/if}
<Steps steps={again && !problem ? [connect] : [createApp, settings, connect]} />
<p class="mt-6 text-sm text-ink-3">The sign-in renews itself and stays in your Mac's Keychain. Davandi asks to read and write posts, and never for your messages.</p>
