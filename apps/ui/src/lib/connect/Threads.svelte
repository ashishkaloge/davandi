<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Steps } from '@davandi/ui/primitives';
	import { posts } from '../posts.svelte.ts';
	import PasteToken from './PasteToken.svelte';

	/** With `again`, only what has to be done for a new token. */
	let { again = false, onconnected }: { again?: boolean; onconnected?: () => void } = $props();
	const APPS = 'https://developers.facebook.com/apps/';
	/** One Meta app is enough for all accounts. */
	const more = $derived(posts.accounts('threads').length > 0);
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href={APPS} target="_blank" rel="noreferrer">Create your Meta app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Choose the use case <strong class="font-semibold">Access the Threads API</strong>. You can skip the business portfolio.</p>
	</div>
{/snippet}

{#snippet permission()}
	<p>Under Permissions, include <strong class="font-semibold">threads_basic</strong> and <strong class="font-semibold">threads_content_publish</strong> for posting.</p>
{/snippet}

{#snippet tester()}
	<p>
		{#if more}In <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">the Meta app you have</a>, open{:else}Under{/if}
		<strong class="font-semibold">App roles</strong>{more ? ' and' : ','} add {more ? 'the' : 'your own'} account as a <strong class="font-semibold">Threads Tester</strong>. Then accept it in Threads under Settings → Account → Website permissions → Invites.
	</p>
{/snippet}

{#snippet token()}
	<div>
		<p>
			{#if again}Open the Threads use case in <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">your Meta app</a>.{:else}Back in the use case, open{/if}
			{again ? 'Under' : ''} <strong class="font-semibold">Settings</strong>{again ? ',' : ' and'} press <strong class="font-semibold">Generate Access Token</strong> beside your account. Paste the token here.
		</p>
		<p class="mt-2 break-words text-sm text-ink-3">
			For Inbox, include <strong class="font-medium">threads_read_replies</strong>. For post insights, include <strong class="font-medium">threads_manage_insights</strong>. Generate a new token after changing permissions.
		</p>
		<PasteToken platform="threads" placeholder="TH…" {onconnected} />
	</div>
{/snippet}

<Steps steps={again ? [token] : more ? [tester, token] : [createApp, permission, tester, token]} />
<p class="mt-6 text-sm text-ink-3">
	Davandi renews the token by itself, as long as it runs at least once in 60 days. It stays in your Mac's Keychain. For pictures, Threads needs a public HTTPS image link. Davandi never uploads a local picture to a hosting service.
</p>
