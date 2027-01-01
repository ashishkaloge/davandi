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

{#snippet scopes()}
	<strong class="font-semibold">instagram_basic</strong>, <strong class="font-semibold">instagram_content_publish</strong> and <strong class="font-semibold">instagram_manage_comments</strong>
{/snippet}

{#snippet permissions()}
	<p class="min-w-0 wrap-anywhere">
		In the Instagram use case, under <strong class="font-semibold">Permissions and features</strong>, add {@render scopes()}.
	</p>
{/snippet}

{#snippet tester()}
	<p>
		{#if more}The account has to be public, a Business or Creator account, and in your app's business portfolio. In <a class="text-accent underline-offset-3 hover:underline" href={APPS} target="_blank" rel="noreferrer">your Meta app</a>, open{:else}Under{/if}
		<strong class="font-semibold">App roles</strong>{more ? ' and' : ','} add the account as an <strong class="font-semibold">Instagram Tester</strong>. Then accept it on Instagram's website, under <strong class="font-semibold">Tester Invites</strong>.
	</p>
{/snippet}

{#snippet systemUser()}
	<p>
		In {@render settings()} for this portfolio, open <strong class="font-semibold">Users → System users</strong>.
		Choose the system user for Davandi. If you don't have one, press <strong class="font-semibold">Add</strong> and choose <strong class="font-semibold">Employee</strong> access.
		Under <strong class="font-semibold">Assign assets</strong>, make sure both your Meta app and the Instagram account are assigned to it.
	</p>
{/snippet}

{#snippet token()}
	<div>
		<p class="min-w-0 wrap-anywhere">
			{#if again}In {@render settings()}, open <strong class="font-semibold">Users → System users</strong> and choose the one for Davandi in this account's portfolio. Press{:else}Beside that system user, press{/if}
			<strong class="font-semibold">Generate token</strong>. Choose your app. Meta recommends <strong class="font-semibold">60 days</strong>.
			If you choose this, reconnect before the token expires. Some portfolios also offer <strong class="font-semibold">Never</strong>.
			Tick only {@render scopes()}. Paste the token here right away.
		</p>
		<PasteToken platform="instagram" name={{ label: 'Instagram name', placeholder: '@yourname' }} placeholder="EAA…" {onconnected} />
	</div>
{/snippet}

{#if more}
	<details class="mb-5 text-ink-2">
		<summary class="cursor-pointer font-medium">{again ? 'No system user for this account?' : 'An account in another business portfolio'}</summary>
		{#if again}
			<p class="my-4">Skip any steps you've already done. Then generate a token below.</p>
			<Steps steps={[createApp, permissions, tester, systemUser]} />
		{:else}
			<p class="my-4">That portfolio needs its own Meta app and system user. Set up the app first, then continue below in that portfolio.</p>
			<Steps steps={[createApp, permissions]} />
		{/if}
	</details>
{/if}
<Steps steps={again ? [token] : more ? [tester, systemUser, token] : [createApp, permissions, tester, systemUser, token]} />
<p class="mt-6 text-sm text-ink-3">
	Reels go up from this Mac. A picture needs the public address of a JPEG. The token stays in your Mac's Keychain.
	If others can't see your first post, sign in to Instagram to check the post and see whether your Meta app is published. Don't post it again.
	Publishing the app requires a verified business and a public page about privacy and data deletion.
</p>
