<script lang="ts">
	import { Button, Command, Notice, Panel, Row, Switch } from '@davandi/ui/primitives';
	import PlainPage from '#lib/PlainPage.svelte';
	import { api } from '#lib/api.ts';
	import { date } from '#lib/format.ts';
	import { app, message } from '#lib/state.svelte.ts';

	let error = $state('');
	let reviewing = $state(false);
	const s = $derived(app.status);

	const update = $derived(s?.updates.available);

	async function change(act: () => Promise<unknown>) {
		try {
			await act();
			await app.poll();
			error = '';
		} catch (e) {
			error = message(e);
		}
	}
</script>

<PlainPage note="How Davandi runs, and where it keeps your history.">
	{#if error}<Notice>{error}</Notice>{/if}
	{#if s}
		{#if s.keychain_blocked?.length}
			<Panel>
				{#each s.keychain_blocked as entry (entry.id)}
					<Row title={entry.label} note="Your Mac blocked this saved sign-in. Review access to open the macOS Keychain dialog. You can decline. Scheduled posts using this account may miss their time.">
						{#snippet control()}
							<Button disabled={reviewing} onclick={async () => {
								reviewing = true;
								await change(() => api.reviewAccess(entry.id));
								reviewing = false;
							}}>Review access</Button>
						{/snippet}
					</Row>
				{/each}
			</Panel>
		{/if}
		{#if s.starts_at_login !== null}
			<Panel>
				<Row title="Start at login" note="GitHub keeps views and clones for 14 days, so Davandi has to run at least that often. This takes effect at your next login.">
					{#snippet control()}
						<Switch label="Start at login" checked={s?.starts_at_login === true} onchange={(on) => change(() => api.startAtLogin(on))} />
					{/snippet}
				</Row>
			</Panel>
		{/if}
		<Panel>
			<Row title="Your data" note="Everything is in this one file. Copy it to keep a backup.">
				<Command label="the location" text={s.data_file} />
			</Row>
			<Row title="Views and clones since" note={s.traffic_since ? date(`${s.traffic_since}T12:00:00`) : 'Nothing saved yet.'} />
		</Panel>
		<Panel>
			<Row title="Look for new versions" note="Once a day Davandi asks GitHub for its newest version, and sends nothing of yours. Your agents tell you about a new one too. It never updates by itself.">
				{#snippet control()}
					<Switch label="Look for new versions" checked={s?.updates.on === true} onchange={(on) => change(() => api.updates({ on }))} />
				{/snippet}
			</Row>
			{#if update}
				<Row title={`Davandi ${update.version} is out`} note={`You have ${update.current}. Your posts, history and sign-ins stay.`}>
					{#snippet control()}
						<Button variant="ghost" href={update.url} target="_blank" rel="noreferrer">See what changed</Button>
						{#if !update.skipped}<Button onclick={() => change(() => api.updates({ skip: update.version }))}>Skip this version</Button>{/if}
					{/snippet}
					{#if update.line}
						<p class="mb-3 text-ink-2">This builds the latest code on <code>main</code>, which may include changes since this release. Review the changes before running this command in Terminal.</p>
						<Command label="the update line" text={update.line} />
					{/if}
					<p class="mt-3 wrap-anywhere text-ink-2">{update.then}</p>
				</Row>
			{/if}
		</Panel>
		<p class="px-1 pt-2 text-sm text-ink-3">Davandi {s.version}</p>
	{/if}
</PlainPage>
