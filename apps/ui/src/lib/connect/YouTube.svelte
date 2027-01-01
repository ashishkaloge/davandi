<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Notice, Steps } from '@davandi/ui/primitives';
	import { api } from '../api.ts';
	import { DATA_API, GOOGLE_APP, googleClient } from '../google.ts';
	import { posts } from '../posts.svelte.ts';
	import { app, message } from '../state.svelte.ts';
	import { signInProblem } from './came-back.ts';

	/** With `account`, the sign-in is for that channel again. */
	let { account }: { again?: boolean; account?: string; onconnected?: () => void } = $props();
	let error = $state('');
	let busy = $state(false);
	let picker = $state<HTMLInputElement>();
	const problem = $derived(error || signInProblem('Google', app.status?.post_sign_in_problem || "Google didn't finish the sign-in. Please try again."));
	/** Google shows the secret of an app only once, so an app that is already here is used again. */
	const from = $derived(account ?? posts.accounts('youtube').find((a) => a.key)?.key ?? undefined);
	const known = $derived(!!from || !!app.status?.youtube.connected);

	async function signIn(file?: File) {
		busy = true;
		error = '';
		try {
			const own = file && (await googleClient(file));
			location.assign((await api.signIn('youtube', own ? { client: own.client_id, secret: own.client_secret } : { account: from })).url);
		} catch (e) {
			error = message(e);
			busy = false;
		}
		if (picker) picker.value = '';
	}
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href={GOOGLE_APP} target="_blank" rel="noreferrer">Make your own Google app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Use the Google account that has your channel. Choose <strong class="font-semibold">Desktop app</strong>, then <strong class="font-semibold">Download JSON</strong>. Google offers that file only once, so keep it.</p>
	</div>
{/snippet}

{#snippet enable()}
	<p>In the same project, press <strong class="font-semibold">Enable</strong> on the <a class="text-accent underline-offset-3 hover:underline" href={DATA_API} target="_blank" rel="noreferrer">YouTube Data API</a>.</p>
{/snippet}

{#snippet fromFile()}
	<div>
		<p>Give Davandi the file, and sign in with the Google account that made the app. Tick both boxes there.</p>
		<input bind:this={picker} type="file" accept=".json,application/json" class="sr-only" tabindex="-1" aria-label="The file from Google"
			onchange={(e) => e.currentTarget.files?.[0] && signIn(e.currentTarget.files[0])} />
		<Button variant={known ? 'plain' : 'main'} class="mt-2.5 w-full" disabled={busy} onclick={() => picker?.click()}>{busy ? 'Opening Google…' : 'Choose the file and sign in'}</Button>
	</div>
{/snippet}

{#if problem}<div class="mb-5"><Notice>{problem}</Notice></div>{/if}
{#if !app.status?.can_save_key}
	<p class="text-ink-2">This works only on a Mac so far.</p>
{:else if known}
	<p>Use the Google app you already made. On Google's page, choose the channel and tick both boxes.</p>
	<Button variant="main" class="mt-3 w-full" disabled={busy} onclick={() => signIn()}>{busy ? 'Opening Google…' : 'Sign in to Google'}</Button>
	<details class="mt-5 text-ink-2">
		<summary class="cursor-pointer font-medium">Another Google app or account</summary>
		<p class="mt-2 mb-5">Your app works only for the account that made it, so another account needs its own. Make a new one too if Google doesn't know yours any more.</p>
		<Steps steps={[createApp, enable, fromFile]} />
	</details>
{:else}
	<Steps steps={[createApp, enable, fromFile]} />
{/if}
<p class="mt-6 text-sm text-ink-3">
	This sign-in can upload videos and see which channel it is. It can't change or delete one. It stays in your Mac's Keychain.
	<a class="underline underline-offset-3" href="https://www.youtube.com/t/terms" target="_blank" rel="noreferrer">YouTube's Terms of Service</a> and
	<a class="underline underline-offset-3" href="https://policies.google.com/privacy" target="_blank" rel="noreferrer">Google's Privacy Policy</a> apply.
</p>
