<script lang="ts">
	import { app } from '#lib/state.svelte.ts';
	import { api, type PublishingHealth } from '#lib/api.ts';
	import { AGENTS } from '#lib/agents.ts';
	import { CommentIcon, TerminalIcon } from '@davandi/ui/icons';
	import { Button, Panel, Row } from '@davandi/ui/primitives';
	import ConnectionCard from '#lib/ConnectionCard.svelte';
	let health = $state.raw<PublishingHealth>();
	let failed = $state(false);
	$effect(() => {
		void app.keychainVersion;
		let current = true;
		void api.posting().then((rules) => {
			if (current) {
				health = rules.health;
				failed = false;
			}
		}).catch(() => { if (current) failed = true; });
		return () => { current = false; };
	});
	const summary = $derived.by(() => {
		if (failed) return 'Could not load account status. Check posting settings.';
		if (!health || (!health.accounts.length && !health.paused)) return 'Choose which accounts each agent can use and where you approve posts.';
		const rows = health.accounts;
		const active = rows.filter((a) => a.ready && !a.paused).length;
		const pending = rows.reduce((total, a) => total + a.pending, 0);
		const scheduled = rows.reduce((total, a) => total + a.scheduled, 0);
		const state = health.paused ? 'All publishing paused' : active + ' of ' + rows.length + ' active';
		return state + ' · ' + pending + ' awaiting approval · ' + scheduled + ' scheduled';
	});
</script>

<div class="space-y-6 pt-4">
	<div class="grid auto-rows-fr gap-4 @min-[43rem]:grid-cols-2 @min-[43rem]:gap-6">
		{#each AGENTS as agent (agent.id)}
			<ConnectionCard place={{ label: agent.label, Icon: agent.open ? CommentIcon : TerminalIcon, href: `/mcp?agent=${agent.id}`, summary: agent.where }} />
		{/each}
	</div>
	<Panel>
		<Row title="Other agents" note="Any agent on this computer that can start an MCP server works too.">
			{#snippet control()}<Button href="/mcp?agent=custom">Set up another agent</Button>{/snippet}
		</Row>
		<Row title="Posting accounts" note={summary}>
			{#snippet control()}<Button href="/posting">Manage accounts</Button>{/snippet}
		</Row>
	</Panel>
</div>
