<script lang="ts">
	import { Button, Notice, Panel, Row, Switch } from '@davandi/ui/primitives';
	import PlainPage from '#lib/PlainPage.svelte';
	import { api, type NoteKind } from '#lib/api.ts';
	import { app, message } from '#lib/state.svelte.ts';

	let error = $state('');
	let sent = $state(false);
	const s = $derived(app.status);

	const NEWS: { kind: NoteKind; title: string; note: string }[] = [
		{ kind: 'stars', title: 'New stars', note: 'Who starred which repo, after the hourly update that finds them.' },
		{ kind: 'issues', title: 'New issues', note: 'When someone else opens an issue.' },
		{ kind: 'weekly', title: 'Your week', note: 'One line on Monday from 9 AM: stars, forks, commits and views.' }
	];
	const TROUBLE: typeof NEWS = [
		{ kind: 'problems', title: 'Updates stop', note: 'At once if GitHub refuses the key or Google ends the sign-in, or after a day without an update.' },
		{ kind: 'key_expiry', title: 'The GitHub key is ending', note: 'Two weeks before, and again three days before.' },
		{ kind: 'posts', title: 'A post needs you', note: "When a post needs approval or the result of a send needs checking." }
	];

	async function change(act: () => Promise<unknown>) {
		try {
			await act();
			error = '';
			await app.poll();
			return true;
		} catch (e) {
			error = message(e);
			return false;
		}
	}
</script>

{#snippet list(items: typeof NEWS)}
	<Panel>
		{#each items as n (n.kind)}
			<Row title={n.title} note={n.note}>
				{#snippet control()}
					<Switch label={n.title} checked={s?.notifications[n.kind] === true} onchange={(on) => change(() => api.notify(n.kind, on))} />
				{/snippet}
			</Row>
		{/each}
	</Panel>
{/snippet}

<PlainPage note="Shown on this Mac while Davandi is running. Nothing goes anywhere else.">
	{#if error}<Notice>{error}</Notice>{/if}
	{#if s?.can_notify}
		{@render list(NEWS)}
		{@render list(TROUBLE)}
		<Panel>
			<Row
				title="Try it"
				note={sent
					? 'Sent. If nothing showed up, open System Settings, then Notifications, and allow Script Editor. Davandi shows them through it.'
					: "Sends one now, to see that your Mac lets them through."}
			>
				{#snippet control()}<Button onclick={async () => (sent = await change(api.testNotification))}>Send a test</Button>{/snippet}
			</Row>
		</Panel>
	{:else}
		<p class="text-ink-2">Notifications work only on a Mac so far.</p>
	{/if}
</PlainPage>
