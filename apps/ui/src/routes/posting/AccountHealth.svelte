<script lang="ts">
	import { Button, Notice, Panel, Row } from '@davandi/ui/primitives';
	import { api, type AccountHealth, type PublishingHealth } from '#lib/api.ts';
	import { date, planned } from '#lib/format.ts';
	import { connectAt, PLATFORMS } from '#lib/places.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { message } from '#lib/state.svelte.ts';

	let { health }: { health: PublishingHealth } = $props();
	let busy = $state(false);
	let error = $state('');

	async function change(paused: boolean, account?: AccountHealth) {
		if (busy) return;
		busy = true;
		error = '';
		try {
			posts.rules = await api.setPaused(paused, account);
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

<Panel>
	<Row title={health.paused ? 'All publishing paused' : 'Publishing queue'}
		note="Pausing stops new posts, replies and likes. Sends already in progress may finish. Posts due during a pause need a new time and approval.">
		{#snippet control()}
			<Button disabled={busy} onclick={() => change(!health.paused)}>{health.paused ? 'Resume queue' : 'Pause queue'}</Button>
		{/snippet}
	</Row>
	{#if error}<Notice>{error}</Notice>{/if}
	{#each health.accounts as a (a.platform + ':' + a.key)}
		{const place = $derived(PLATFORMS[a.platform])}
		{const label = $derived(place.label + ' · ' + (a.name ?? 'Disconnected ' + a.key.slice(0, 6)))}
		<Row title={label}>
			{#snippet note()}
				<p class="text-sm">
					{#if a.problem}<span class="text-bad">{a.problem}</span>{:else}{a.paused ? 'Paused' : health.paused ? 'Queue paused' : 'Ready'}{/if}
					{#if a.pending} · {a.pending} awaiting approval{/if}
					{#if a.scheduled} · {a.scheduled} scheduled{a.next_at ? ', next ' + planned(a.next_at) : ''}{/if}
					{#if a.ends_at && !a.renew_idle} · Login ends {date(a.ends_at)}{/if}
				</p>
				{#if health.restricted}
					<p class="wrap-anywhere text-sm">
						{#each a.assignments as assignment, index (assignment.profile)}
							{const week = $derived(assignment.week)}
							{index ? ' · ' : ''}{assignment.profile}{week ? ' (' + (week.davandi + week.outside) + '/' + week.limit + ' this week)' : ''}
						{:else}
							No agent assigned
						{/each}
					</p>
				{/if}
			{/snippet}
			{#snippet control()}
				{#if a.keychain_blocked}
					<Button variant="ghost" href="/general" aria-label={`Review access for ${label}`}>Review access</Button>
				{:else if !a.ready}
					<Button variant="ghost" href={connectAt(a.platform)}>Check connection</Button>
				{/if}
				{#if a.key && a.name !== null}
					<Button variant={a.paused ? 'plain' : 'ghost'} disabled={busy} aria-label={(a.paused ? 'Resume ' : 'Pause ') + label}
						onclick={() => change(!a.paused, a)}>{a.paused ? 'Resume account' : 'Pause account'}</Button>
				{/if}
			{/snippet}
		</Row>
	{:else}
		<p class="text-sm text-ink-2">Connect a posting account to see its status and queue here.</p>
	{/each}
</Panel>
