<script lang="ts">
	import { page } from '$app/state';
	import { Button, Modal, Notice, Panel, Row, Section } from '@davandi/ui/primitives';
	import { api, type Account } from './api.ts';
	import { CONNECT } from './connect/index.ts';
	import ConnectionCard from './ConnectionCard.svelte';
	import { date } from './format.ts';
	import { PLATFORMS, type PlatformId } from './places.ts';
	import { posts } from './posts.svelte.ts';
	import { message } from './state.svelte.ts';

	/** The accounts Davandi posts as on one platform, and the card that connects one. */
	let { platform }: { platform: PlatformId } = $props();
	const place = $derived(PLATFORMS[platform]);
	const Card = $derived(CONNECT[platform]!);
	const accounts = $derived(posts.accounts(platform));
	/** What these need before anyone sets them up, so their card waits for a yes. */
	const FIRST: Partial<Record<PlatformId, { title: string; note: string; button: string }>> = {
		x: { title: 'Post to X from Davandi', note: 'X charges for each post. Copying your draft from Create into Buffer stays free.', button: 'Set up direct publishing' },
		youtube: { title: 'Upload videos from Davandi', note: 'It needs a sign-in of its own, so the one for your numbers can still only read.', button: 'Connect a channel' }
	};
	const first = $derived(accounts.length ? undefined : FIRST[platform]);

	const works = (a: Account) => posts.destination(platform, null, a.key) === 'Ready';
	const came = $derived(page.url.searchParams.get('sign-in'));
	const asked = $derived((!!came && came !== 'done') || page.url.searchParams.has('uploads'));
	const lost = $derived(accounts.filter((a) => !works(a)));
	const only = $derived(lost.length === 1 ? lost[0]!.key : undefined);
	/**
	 * What the card is open for: the key of one of these accounts, or another one. It holds no account
	 * itself, because those are new after each look at Davandi, and the card would close by itself.
	 */
	let connecting = $derived<{ again?: string } | null>(asked ? {} : only !== undefined ? { again: only } : null);
	let leaving = $state(false);
	let account = $state.raw<Account>();
	let busy = $state(false);
	let error = $state('');

	/** What ends a connection that has no date, where it isn't only the user. */
	const ENDS: Partial<Record<PlatformId, string>> = { facebook: 'It works until you change your Facebook password. Facebook can also end it after 90 days without a post.' };
	const note = (a: Account) =>
		a.problem ??
		(!a.ends_at ? ENDS[platform] ?? 'It works until you take it back.'
			: a.renew_idle ? `Davandi renews the token by itself. Without that, it would end on ${date(a.ends_at)}.`
			: `The token works until about ${date(a.ends_at)}. Then ${place.label} wants a new one.`);

	async function leave() {
		busy = true;
		try {
			await api.disconnect(platform, account?.key ?? '');
			await posts.read();
			error = '';
		} catch (e) {
			error = message(e);
		}
		busy = leaving = false;
	}
</script>

{#snippet card()}
	<div class="flex justify-center py-4">
		<ConnectionCard {place} note={platform === 'youtube' ? 'For uploading videos.' : undefined}><Card again={connecting?.again !== undefined} account={connecting?.again} onconnected={() => (connecting = null)} /></ConnectionCard>
	</div>
{/snippet}

{#if !accounts.length && !first}
	{@render card()}
{:else}
	<Section title="Accounts" note={platform === 'x' && accounts.length ? 'Reading its inbox and numbers may use X API credits' : undefined}>
		{#snippet action()}
			{#if connecting}<Button variant="ghost" onclick={() => (connecting = null)}>Not now</Button>
			{:else if !first}<Button variant="ghost" onclick={() => (connecting = {})}>Add account</Button>{/if}
		{/snippet}
		<div class="space-y-4">
			{#if error}<Notice>{error}</Notice>{/if}
			{#if !connecting || accounts.length}
				<Panel>
					{#if first}
						<Row title={first.title} note={first.note}>
							{#snippet control()}<Button onclick={() => (connecting = {})}>{first.button}</Button>{/snippet}
						</Row>
					{/if}
					{#each accounts as a (a.key)}
						<Row title={works(a) ? a.name : `${a.name} needs to reconnect`} note={note(a)}>
							{#snippet control()}
								{#if connecting?.again !== a.key}<Button variant={works(a) ? 'ghost' : 'main'} onclick={() => (connecting = { again: a.key })}>Connect again</Button>{/if}
								<Button variant="ghost" onclick={() => { account = a; leaving = true; }}>Disconnect</Button>
							{/snippet}
						</Row>
					{/each}
				</Panel>
			{/if}
			{#if connecting}{@render card()}{/if}
		</div>
	</Section>
{/if}

<Modal bind:open={leaving} title="Disconnect {account?.name} from {place.label}?">
	<p class="text-ink-2">Davandi deletes the login from your Keychain. Your drafts stay. Scheduled posts for this account will need fresh approval.</p>
	{#if platform === 'youtube'}
		<p class="mt-3 text-ink-2">Google then ends everything your app was allowed to do for this channel. If Davandi reads its numbers with the same app, sign in again there too.</p>
	{/if}
	{#snippet actions()}
		<Button onclick={() => (leaving = false)}>Keep it</Button>
		<Button variant="danger" disabled={busy} onclick={leave}>Disconnect</Button>
	{/snippet}
</Modal>
