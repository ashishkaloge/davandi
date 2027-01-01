<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Steps } from '@davandi/ui/primitives';
	import PasteToken from './PasteToken.svelte';

	let { onconnected }: { again?: boolean; onconnected?: () => void } = $props();
</script>

{#snippet make()}
	<div>
		<Button class="-mt-1.5 w-full" href="https://bsky.app/settings/app-passwords" target="_blank" rel="noreferrer">Make an app password <ExternalIcon aria-hidden="true" /></Button>
		<p class="mt-2">Name it Davandi, and copy it. Leave access to your direct messages off.</p>
	</div>
{/snippet}

{#snippet paste()}
	<div>
		<p>Paste it here with your handle.</p>
		<PasteToken platform="bluesky" name={{ label: 'Bluesky handle', placeholder: 'you.bsky.social' }} label="App password" placeholder="abcd-efgh-ijkl-mnop" {onconnected} />
	</div>
{/snippet}

<Steps steps={[make, paste]} />
<p class="mt-6 text-sm text-ink-3">An app password can post but can't change your account, and you can take it back on Bluesky at any time. It has no end date, and stays in your Mac's Keychain.</p>
