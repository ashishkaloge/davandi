<script lang="ts">
	import { Command, Notice, Panel, Row, Switch } from '@davandi/ui/primitives';
	import PlainPage from '#lib/PlainPage.svelte';
	import { api } from '#lib/api.ts';
	import { date } from '#lib/format.ts';
	import { app, message } from '#lib/state.svelte.ts';

	let error = $state('');
	const s = $derived(app.status);

	async function startAtLogin(on: boolean) {
		try {
			await api.startAtLogin(on);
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
		{#if s.starts_at_login !== null}
			<Panel>
				<Row title="Start at login" note="GitHub keeps views and clones for 14 days, so Davandi has to run at least that often. This takes effect at your next login.">
					{#snippet control()}
						<Switch label="Start at login" checked={s?.starts_at_login === true} onchange={startAtLogin} />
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
		<p class="px-1 pt-2 text-sm text-ink-3">Davandi {s.version}</p>
	{/if}
</PlainPage>
