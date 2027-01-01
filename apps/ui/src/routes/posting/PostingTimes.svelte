<script lang="ts">
	import { Button, Input, Notice, Panel, Row, Select } from '@davandi/ui/primitives';
	import { api, type PostingTime } from '#lib/api.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { weekdays } from '#lib/slots.ts';
	import { message } from '#lib/state.svelte.ts';

	const accounts = $derived(posts.readyAccounts);
	const options = [{value: -1, label: 'Weekdays'}, {value: -2, label: 'Every day'},
		...weekdays.map((label, value) => ({ label, value }))];
	let selected = $state('');
	const account = $derived(selected || accounts[0]?.value || '');
	const times = $derived(posts.rules?.posting_times?.[account] ?? []);
	let day = $state(-1);
	let at = $state('09:00');
	let busy = $state(false);
	let error = $state('');
	const additions = $derived(weekdays.flatMap((_, i) =>
		(day === i || day === -2 || (day === -1 && i < 5)) && !times.some((t) => t.day === i && t.at === at)
			? [{day: i, at}] : []));

	async function save(next: PostingTime[]) {
		if (!account || busy) return;
		busy = true;
		error = '';
		try {
			const updated = await api.setTimes(account, next);
			if (posts.rules) posts.rules = { ...posts.rules, posting_times: updated.posting_times };
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
</script>

<div id="times">
	<Panel>
		<Row title="Posting times" note={accounts.length
			? 'Choose preferred times on this Mac. Use next slot fills the next free time in Create. You still review and schedule each post.'
			: 'Connect a publishing account to save preferred times for each day.'}>
			{#snippet control()}
				{#if accounts.length}
					<fieldset disabled={busy} class="min-w-0">
						<Select label="Posting times for account" value={account} options={accounts} onchange={(key) => { selected = key; error = ''; }} />
					</fieldset>
				{/if}
			{/snippet}
			{#if account}
				<fieldset disabled={busy} class="flex flex-wrap items-center gap-2">
					<Select label="Posting days" options={options} value={day} onchange={(value) => (day = value)} />
					<Input type="time" label="Preferred posting time" bind:value={at} />
					<Button disabled={!at || !additions.length} onclick={() => save([...times, ...additions])}>Add time</Button>
				</fieldset>
				{#if times.length}
					<div class="mt-3 flex flex-wrap gap-2" aria-label="Saved posting times">
						{#each times as t (t.day + t.at)}
							<Button disabled={busy} aria-label={'Remove ' + weekdays[t.day] + ' ' + t.at} onclick={() => save(times.filter((item) => item !== t))}>
								{weekdays[t.day]} {t.at} <span aria-hidden="true">×</span>
							</Button>
						{/each}
					</div>
				{/if}
				{#if error}<Notice>{error}</Notice>{/if}
			{/if}
		</Row>
	</Panel>
</div>
