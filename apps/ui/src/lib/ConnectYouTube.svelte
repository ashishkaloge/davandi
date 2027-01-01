<script lang="ts">
	import { page } from '$app/state';
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Notice, Steps } from '@davandi/ui/primitives';
	import { DATA_API, GOOGLE_APP, googleClient, googleProblem } from './google.ts';
	import { app, message } from './state.svelte.ts';

	const APIS = [
		{ name: 'YouTube Data API', href: DATA_API },
		{ name: 'YouTube Analytics API', href: 'https://console.cloud.google.com/marketplace/product/google/youtubeanalytics.googleapis.com' }
	];

	let error = $state('');
	let busy = $state(false);
	let picker = $state<HTMLInputElement>();
	const problem = $derived(error || googleProblem(page.url, app.status?.youtube));

	async function use(file: File | undefined) {
		if (!file) return;
		busy = true;
		error = '';
		try {
			await app.signInToYouTube(await googleClient(file));
		} catch (e) {
			error = message(e);
			busy = false;
		}
		if (picker) picker.value = '';
	}
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href={GOOGLE_APP} target="_blank" rel="noreferrer">
			Make your own Google app <ExternalIcon aria-hidden="true" />
		</Button>
		<p class="mt-2">Use the Google account that has your channel. Choose <strong class="font-semibold">Desktop app</strong>, then <strong class="font-semibold">Download JSON</strong>. Google offers that file only once, so keep it.</p>
	</div>
{/snippet}

{#snippet enableApis()}
	<div>
		<p>In the same project, press <strong class="font-semibold">Enable</strong> on both.</p>
		<ul class="mt-2 space-y-1">
			{#each APIS as { name, href } (name)}
				<li><a class="inline-flex items-center gap-1 text-accent underline-offset-3 hover:underline" {href} target="_blank" rel="noreferrer">{name}<ExternalIcon class="size-3.5" aria-hidden="true" /></a></li>
			{/each}
		</ul>
	</div>
{/snippet}

{#snippet signIn()}
	<div>
		<p>Give Davandi the file, and sign in with the account that has your channel.</p>
		{#if app.status?.can_save_key}
			<input bind:this={picker} type="file" accept=".json,application/json" class="sr-only" tabindex="-1" aria-label="The file from Google" onchange={(e) => use(e.currentTarget.files?.[0])} />
			<Button variant="main" class="mt-2.5 w-full" disabled={busy} onclick={() => picker?.click()}>{busy ? 'Opening Google…' : 'Choose the file and sign in'}</Button>
		{:else}
			<p class="mt-2 text-sm text-ink-2">This works only on a Mac so far.</p>
		{/if}
	</div>
{/snippet}

{#if problem}<div class="mb-5"><Notice>{problem}</Notice></div>{/if}
<Steps steps={[createApp, enableApis, signIn]} />
<p class="mt-6 text-sm text-ink-3">
	This sign-in can only read. Davandi keeps your channel's numbers and video titles on this Mac until you disconnect, and the sign-in in your Keychain.
	<a class="underline underline-offset-3" href="https://www.youtube.com/t/terms" target="_blank" rel="noreferrer">YouTube's Terms of Service</a> and
	<a class="underline underline-offset-3" href="https://policies.google.com/privacy" target="_blank" rel="noreferrer">Google's Privacy Policy</a> apply.
</p>
