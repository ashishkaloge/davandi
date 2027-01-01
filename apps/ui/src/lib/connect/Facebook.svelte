<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Input, Steps } from '@davandi/ui/primitives';
	import { posts } from '../posts.svelte.ts';
	import PasteToken from './PasteToken.svelte';

	/** With `again`, only what has to be done for a new token. */
	let { again = false, onconnected }: { again?: boolean; onconnected?: () => void } = $props();
	/** One Meta app is enough for all Pages of its owner. */
	const more = $derived(posts.accounts('facebook').length > 0);
	let wanted = $state('');
</script>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://developers.facebook.com/apps/" target="_blank" rel="noreferrer">Create your Meta app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Press <strong class="font-semibold">Create App</strong> and choose <strong class="font-semibold">Manage everything on your Page</strong>. You can skip the business portfolio.</p>
	</div>
{/snippet}

{#snippet permissions()}
	<p class="min-w-0 wrap-anywhere">
		In that use case, add <strong class="font-semibold">pages_manage_posts</strong>, <strong class="font-semibold">pages_read_engagement</strong>, <strong class="font-semibold">pages_manage_engagement</strong> and
		<strong class="font-semibold">pages_read_user_content</strong>.
	</p>
{/snippet}

{#snippet publish()}
	<p>Under <strong class="font-semibold">App settings → Basic</strong>, add an icon, a category and the addresses for privacy and data deletion. Both can lead to one public page of yours that says what the app does with data and how to have it deleted. Then press <strong class="font-semibold">Publish</strong>. Until then, people without an app role may not see the posts.</p>
{/snippet}

{#snippet token()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://developers.facebook.com/tools/explorer/" target="_blank" rel="noreferrer">Make a token <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2 min-w-0 wrap-anywhere">
			Choose your app and <strong class="font-semibold">User Token</strong>. Add <strong class="font-semibold">pages_show_list</strong>, <strong class="font-semibold">business_management</strong>, <strong class="font-semibold">pages_manage_posts</strong>,
			<strong class="font-semibold">pages_read_engagement</strong>, <strong class="font-semibold">pages_manage_engagement</strong> and <strong class="font-semibold">pages_read_user_content</strong>. Then press
			<strong class="font-semibold">Generate Access Token</strong> and tick your Page.
		</p>
	</div>
{/snippet}

{#snippet extend()}
	<div>
		<p>Press the <strong class="font-semibold">i</strong> beside the token, then <strong class="font-semibold">Open in Access Token Tool</strong> and <strong class="font-semibold">Extend Access Token</strong>. Paste the new one here.</p>
		<div class="mt-2.5"><Input label="Facebook Page" placeholder="Page name, if the token covers several" autocomplete="off" bind:value={wanted} /></div>
		<PasteToken platform="facebook" placeholder="EAA…" organization={wanted.trim() || undefined} {onconnected} />
	</div>
{/snippet}

<Steps steps={again || more ? [token, extend] : [createApp, permissions, publish, token, extend]} />
<p class="mt-6 text-sm text-ink-3">
	Davandi keeps only the Page's own token, in your Mac's Keychain. It has no end date, but Facebook ends it if you change your password, and can end it after 90 days without a post. No app can post to a personal profile.
</p>
