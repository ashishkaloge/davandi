<script lang="ts">
	import { ExternalIcon } from '@davandi/ui/icons';
	import { Button, Modal, Notice, Panel, Row, Section } from '@davandi/ui/primitives';
	import { api } from './api.ts';
	import { ago, date, plural, time } from './format.ts';
	import { app, message } from './state.svelte.ts';

	/** The key, what it covers and when it was last used, at the foot of GitHub's page. */
	let removing = $state(false);
	let error = $state('');
	const s = $derived(app.status);
	const expiry = $derived(s?.key_expires?.replace(' UTC', 'Z').replace(' ', 'T'));
	const tracked = $derived(app.repos.filter((r) => r.visible));
	const pinned = $derived(tracked.filter((r) => r.pinned));

	async function remove() {
		try {
			await api.removeKey();
			await app.poll();
			error = '';
		} catch (e) {
			error = message(e);
		}
		removing = false;
	}
</script>

<Section title="Connection" note="a key that can only read" class="mt-10">
	<div class="space-y-4">
		{#if error}<Notice>{error}</Notice>{/if}
		{#if s}
			<Panel>
				{#if s.has_key}
					<Row title={s.login ? `Connected as ${s.login}` : 'Connected'} note={expiry ? `The key works until ${date(expiry)}.` : "The key has no end date."}>
						{#snippet control()}
							{#if s?.can_save_key}
								<Button onclick={() => (app.addingKey = true)}>Use a new key</Button>
								<Button variant="danger" onclick={() => (removing = true)}>Remove</Button>
							{/if}
						{/snippet}
					</Row>
					<Row title="Repos" note={`${plural(tracked.length, 'repo')} tracked, and ${pinned.length} in the sidebar. The key itself decides which ones Davandi can see.`}>
						{#snippet control()}
							<Button href="/repos">Choose for the sidebar</Button>
							<Button variant="ghost" href="https://github.com/settings/personal-access-tokens" target="_blank" rel="noreferrer">
								Edit the key <ExternalIcon aria-hidden="true" />
							</Button>
						{/snippet}
					</Row>
				{:else}
					<Row title="Not connected" note="Nothing new is saved until you add a key.">
						{#snippet control()}<Button variant="main" onclick={() => (app.addingKey = true)}>Connect GitHub</Button>{/snippet}
					</Row>
				{/if}
			</Panel>
			<Panel>
				<Row
					title={s.syncing ? 'Updating now' : s.last_sync ? `Updated ${ago(s.last_sync, app.now)}` : 'Not updated yet'}
					note={s.has_key && s.next_sync && !s.syncing ? `Once an hour while Davandi is running. The next one is due around ${time(s.next_sync)}.` : 'Once an hour while Davandi is running.'}
				>
					{#snippet control()}
						<Button disabled={!s?.has_key || s.syncing} onclick={() => app.refresh()}>Update now</Button>
					{/snippet}
				</Row>
			</Panel>
			{#if s.problems.length}
				<Panel>
					<Row title="Couldn't be read">
						<ul class="space-y-3">
							{#each s.problems as p (`${p.repo} ${p.part}`)}
								<li>
									<a class="font-medium underline-offset-3 hover:underline" href={`/repo/${p.repo}`}>{p.repo}</a>, {p.part}
									<p class="text-ink-2">{p.message}</p>
								</li>
							{/each}
						</ul>
					</Row>
				</Panel>
			{/if}
		{/if}
	</div>
</Section>

<Modal bind:open={removing} title="Remove the key?">
	<p class="text-ink-2">Davandi stops collecting. Everything saved so far stays.</p>
	{#snippet actions()}
		<Button onclick={() => (removing = false)}>Keep it</Button>
		<Button variant="danger" onclick={remove}>Remove key</Button>
	{/snippet}
</Modal>
