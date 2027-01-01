<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Steps } from '@davandi/ui/primitives';
	import { posts } from '../posts.svelte.ts';
	import PasteToken from './PasteToken.svelte';

	/** With `again`, only what has to be done for a new token. */
	let { again = false, onconnected }: { again?: boolean; onconnected?: () => void } = $props();
	const APPS = 'https://developers.facebook.com/apps/';
	/** One Meta app is enough for all accounts of the same portfolio. */
	const more = $derived(posts.accounts('instagram').length > 0);
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href={APPS} target="_blank" rel="noreferrer">Create your Meta app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Choose <strong class="font-semibold">Manage messaging &amp; content on Instagram</strong> and your business portfolio. The account has to be public, a Business or Creator account, and in that portfolio.</p>
	</div>
{/snippet}

{#snippet configure()}
	<p class="min-w-0 wrap-anywhere">
		In the use case, open <strong class="font-semibold">API setup with Unified login</strong> and press <strong class="font-semibold">Create new configuration</strong>. Set the token to never expire, and keep
		<strong class="font-semibold">instagram_basic</strong>, <strong class="font-semibold">instagram_content_publish</strong> and <strong class="font-semibold">instagram_manage_comments</strong>.
	</p>
{/snippet}

{#snippet tester()}
	<p>
		{#if more}The account has to be public, a Business or Creator account, and in the same business portfolio. In <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">the Meta app you have</a>, open{:else}Under{/if}
		<strong class="font-semibold">App roles</strong>{more ? ' and' : ','} add the account as an <strong class="font-semibold">Instagram Tester</strong>. Then accept it on Instagram's website, under <strong class="font-semibold">Tester Invites</strong>.
	</p>
{/snippet}

{#snippet token()}
	<div>
		<p>
			{#if again}Open the Instagram use case in <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">your Meta app</a>.{:else}Go back to the use case.{/if}
			Under <strong class="font-semibold">Generate access tokens</strong>, press <strong class="font-semibold">Generate token</strong> beside the account. It's shown once, so paste it here right away.
		</p>
		<PasteToken platform="instagram" name={{ label: 'Instagram name', placeholder: '@yourname' }} placeholder="EAA…" {onconnected} />
	</div>
{/snippet}

<Steps steps={again ? [token] : more ? [tester, token] : [createApp, configure, tester, token]} />
{#if more && !again}
	<details class="mt-5 text-ink-2">
		<summary class="cursor-pointer font-medium">An account in another business portfolio</summary>
		<p class="mt-2 mb-5">It needs a Meta app of its own. Make that first, and then do the steps above in it.</p>
		<Steps steps={[createApp, configure]} />
	</details>
{/if}
<p class="mt-6 text-sm text-ink-3">
	Reels go up from this Mac. A picture needs the public address of a JPEG, because Instagram gets it from there. If others can't see your first post, press Publish in your Meta app, which asks for a public page of yours about privacy and data deletion. The token stays in your Mac's Keychain.
</p>
