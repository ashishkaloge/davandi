<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Modal, Notice, Panel, Row, Section } from '@davandi/ui/primitives';
	import { page } from '$app/state';
	import { api } from './api.ts';
	import { ago, date } from './format.ts';
	import { googleProblem } from './google.ts';
	import { posts } from './posts.svelte.ts';
	import { app, message } from './state.svelte.ts';

	let leaving = $state(false);
	let busy = $state(false);
	let error = $state('');
	const s = $derived(app.status);
	const y = $derived(s?.youtube);

	const problem = $derived(error || googleProblem(page.url, y));
	const signIn = () => app.signInToYouTube().catch((e) => (error = message(e)));
	async function leave() {
		busy = true;
		try {
			await api.leaveYouTube();
			await app.poll();
			error = '';
		} catch (e) {
			error = message(e);
		}
		busy = leaving = false;
	}
</script>

<Section title="Numbers" note="a sign-in that can only read" class="mt-10">
	<div class="space-y-4">
		{#if problem}<Notice>{problem}</Notice>{/if}
		{#if s && y}
				<Panel>
					<Row
						title={y.signed_out ? 'Signed out by Google' : y.channel ? `Connected to ${y.channel.title}` : 'Connected'}
						note={y.deleted_after
							? `Sign in again before ${date(y.deleted_after)}. After that, YouTube's rules have Davandi delete its numbers.`
							: y.signed_out
								? 'The saved YouTube numbers were removed. Sign in again to read them back.'
								: 'Google can end this after six months without an update. Davandi then asks you to sign in again.'}
					>
						{#snippet control()}
							{#if y.signed_out}<Button variant="main" onclick={signIn}>Sign in again</Button>{/if}
							<Button variant="danger" onclick={() => (leaving = true)}>Disconnect</Button>
						{/snippet}
					</Row>
				</Panel>
				<Panel>
					<Row
						title={s.syncing ? 'Updating now' : y.last_sync ? `Updated ${ago(y.last_sync, app.now)}` : 'Not updated yet'}
						note={y.last_error ?? 'Once an hour while Davandi is running. YouTube itself finishes a day two or three days later.'}
					>
						{#snippet control()}<Button disabled={s.syncing} onclick={() => app.refresh()}>Update now</Button>{/snippet}
					</Row>
				</Panel>
				<Panel>
					<Row title="What Davandi keeps" note="Your channel's name and numbers, and your videos' titles and numbers, in the file on this Mac. Nothing goes anywhere else.">
						<div class="-ml-3.5 flex flex-wrap">
							<Button variant="ghost" href="https://www.youtube.com/t/terms" target="_blank" rel="noreferrer">YouTube's Terms of Service <ExternalIcon aria-hidden="true" /></Button>
							<Button variant="ghost" href="https://policies.google.com/privacy" target="_blank" rel="noreferrer">Google's Privacy Policy <ExternalIcon aria-hidden="true" /></Button>
							<Button variant="ghost" href="https://myaccount.google.com/connections" target="_blank" rel="noreferrer">Access in your Google account <ExternalIcon aria-hidden="true" /></Button>
						</div>
					</Row>
				</Panel>
		{/if}
	</div>
</Section>

<Modal bind:open={leaving} title="Disconnect YouTube?">
	<p class="text-ink-2">
		This also deletes every YouTube number saved here, because YouTube's rules ask for it. If you connect again later, Davandi reads your history back from YouTube.
	</p>
	{#if posts.accounts('youtube').length}
		<p class="mt-3 text-ink-2">Google then ends everything your app was allowed to do. If you upload with the same app, connect that channel again too.</p>
	{/if}
	{#snippet actions()}
		<Button onclick={() => (leaving = false)}>Keep it</Button>
		<Button variant="danger" disabled={busy} onclick={leave}>Disconnect and delete</Button>
	{/snippet}
</Modal>
