<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Steps } from '@davandi/ui/primitives';
	import { posts } from '../posts.svelte.ts';
	import PasteToken from './PasteToken.svelte';

	/** With `again`, only what has to be done for a new token. */
	let { again = false, onconnected }: { again?: boolean; onconnected?: () => void } = $props();
	const APPS = 'https://developers.facebook.com/apps/';
	const SETTINGS = 'https://business.facebook.com/settings';
	/** One Meta app and one system user are enough for all accounts of the same portfolio. */
	const more = $derived(posts.accounts('instagram').length > 0);
</script>

{#snippet settings()}<a class="text-accent underline-offset-3 hover:underline" href={SETTINGS} target="_blank" rel="noreferrer">Business settings</a>{/snippet}

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href={APPS} target="_blank" rel="noreferrer">Create your Meta app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Press <strong class="font-semibold">Create App</strong>, then choose <strong class="font-semibold">Manage messaging &amp; content on Instagram</strong> and your business portfolio. The account has to be public, a Business or Creator account, and in that portfolio. Keep this app apart from one that posts to a Page.</p>
	</div>
{/snippet}

{#snippet permissions()}
	<p class="min-w-0 wrap-anywhere">
		In the use case, under <strong class="font-semibold">Permissions and features</strong>, add <strong class="font-semibold">instagram_basic</strong>,
		<strong class="font-semibold">instagram_content_publish</strong> and <strong class="font-semibold">instagram_manage_comments</strong>.
	</p>
{/snippet}

{#snippet tester()}
	<p>
		{#if more}The account has to be public, a Business or Creator account, and in the same business portfolio. In <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">the Meta app you have</a>, open{:else}Under{/if}
		<strong class="font-semibold">App roles</strong>{more ? ' and' : ','} add the account as an <strong class="font-semibold">Instagram Tester</strong>. Then accept it on Instagram's website, under <strong class="font-semibold">Tester Invites</strong>.
	</p>
{/snippet}

{#snippet systemUser()}
	<p>
		In {@render settings()}, open <strong class="font-semibold">Users → System users</strong>.
		{#if more}Choose the one you made for Davandi. Under <strong class="font-semibold">Assign assets</strong>, give it the new Instagram account.{:else}Press <strong class="font-semibold">Add</strong> and make one with <strong class="font-semibold">Employee</strong> access. Under <strong class="font-semibold">Assign assets</strong>, give it your Meta app and the Instagram account.{/if}
	</p>
{/snippet}

{#snippet token()}
	<div>
		<p class="min-w-0 wrap-anywhere">
			{#if again}In {@render settings()}, open <strong class="font-semibold">Users → System users</strong> and choose the one you made for Davandi. Press{:else}Beside that system user, press{/if}
			<strong class="font-semibold">Generate token</strong>. Choose your app and <strong class="font-semibold">Never</strong>, and tick only <strong class="font-semibold">instagram_basic</strong>,
			<strong class="font-semibold">instagram_content_publish</strong> and <strong class="font-semibold">instagram_manage_comments</strong>. Paste the token here right away.
		</p>
		<PasteToken platform="instagram" name={{ label: 'Instagram name', placeholder: '@yourname' }} placeholder="EAA…" {onconnected} />
	</div>
{/snippet}

<Steps steps={again ? [token] : more ? [tester, systemUser, token] : [createApp, permissions, tester, systemUser, token]} />
{#if more && !again}
	<details class="mt-5 text-ink-2">
		<summary class="cursor-pointer font-medium">An account in another business portfolio</summary>
		<p class="mt-2 mb-5">It needs a Meta app and a system user of its own. Make the app first. Then do the steps above with it, and press <strong class="font-semibold">Add</strong> under System users to make a new one.</p>
		<Steps steps={[createApp, permissions]} />
	</details>
{/if}
<p class="mt-6 text-sm text-ink-3">
	Reels go up from this Mac. A picture needs the public address of a JPEG, because Instagram gets it from there. If others can't see your first post, the Meta app has to be published. For that Meta wants a business it has verified, and a public page of yours about privacy and data deletion. The token stays in your Mac's Keychain.
</p>
