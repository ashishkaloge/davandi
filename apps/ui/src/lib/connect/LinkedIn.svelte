<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Input, Segmented, Steps } from '@davandi/ui/primitives';
	import PasteToken from './PasteToken.svelte';

	/** With `again`, only what has to be done once the 60 days are over. */
	let { again = false, onconnected }: { again?: boolean; onconnected?: () => void } = $props();
	let kind = $state('profile');
	let organization = $state('');
	const page = $derived(kind === 'page');
</script>

<div class="mb-5">
	<Segmented label="Post as" options={[{ value: 'profile', label: 'Personal profile' }, { value: 'page', label: 'Company Page' }]} value={kind} onchange={(next) => (kind = next)} />
</div>

{#snippet createApp()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://www.linkedin.com/developers/apps/new" target="_blank" rel="noreferrer">Create your LinkedIn app <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">{page ? 'Use a Page you administer. Davandi will check your access.' : 'LinkedIn asks for a Page and a logo to create the app. Posts still go out as you.'}</p>
	</div>
{/snippet}

{#snippet products()}
	<div>
		{#if page}
			<p>Request <strong class="font-semibold">Community Management API</strong> in Products. Wait for LinkedIn to approve your app.</p>
		{:else}
			<p>In Products, request <strong class="font-semibold">Share on LinkedIn</strong> and <strong class="font-semibold">Sign In with LinkedIn using OpenID Connect</strong>.</p>
		{/if}
	</div>
{/snippet}

{#snippet token()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://www.linkedin.com/developers/tools/oauth/token-generator" target="_blank" rel="noreferrer">Make a token <ExternalIcon aria-hidden="true" /></Button>
		{#if page}
			<p class="my-2 wrap-anywhere">Select <strong class="font-semibold">rw_organization_admin</strong> and <strong class="font-semibold">w_organization_social</strong>. Enter the Page ID from its admin URL.</p>
			<Input label="LinkedIn Page ID" placeholder="Numeric Page ID" inputmode="numeric" autocomplete="off" bind:value={organization} />
		{:else}
			<p class="mt-2 wrap-anywhere">Select <strong class="font-semibold">openid</strong>, <strong class="font-semibold">profile</strong> and <strong class="font-semibold">w_member_social</strong>.</p>
		{/if}
		{#key kind}
			<PasteToken platform="linkedin" placeholder="AQ…" organization={page ? organization.trim() : undefined} ready={!page || /^[1-9]\d*$/.test(organization.trim())} {onconnected} />
		{/key}
	</div>
{/snippet}

<Steps steps={again ? [token] : [createApp, products, token]} />
<details class="mt-5 text-sm text-ink-2">
	<summary class="cursor-pointer font-medium">Inbox and analytics access</summary>
	<p class="mt-2 wrap-anywhere">
		{#if page}
			Page analytics use administrator access. For comments and reactions, request r_organization_social_feed and w_organization_social_feed.
		{:else}
			For analytics, request r_member_postAnalytics. For comments and reactions, request r_member_social_feed and w_member_social_feed.
		{/if}
		LinkedIn restricts access to approved apps.
	</p>
</details>
<p class="mt-4 text-sm text-ink-3">Davandi stores the token in your Mac’s Keychain. Reconnect with a fresh token when it expires.</p>
