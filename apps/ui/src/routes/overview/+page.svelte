<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type PublishingHealth } from '#lib/api.ts';
	import { CommentIcon, TerminalIcon } from '@davandi/ui/icons';
	import { Button, Panel, Row } from '@davandi/ui/primitives';
	import ConnectionCard from '#lib/ConnectionCard.svelte';
	let health = $state.raw<PublishingHealth>();
	let failed = $state(false);
	onMount(() => {
		void api.posting().then((rules) => (health = rules.health)).catch(() => (failed = true));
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
		<ConnectionCard place={{ label: 'Claude', Icon: CommentIcon, href: '/mcp?agent=claude', summary: 'Draft and schedule posts from Claude Code.' }} />
		<ConnectionCard place={{ label: 'Codex', Icon: TerminalIcon, href: '/mcp?agent=codex', summary: 'Manage posts from your Codex chats.' }} />
	</div>
	<Panel>
		<Row title="Other agents" note="Use Gemini, Antigravity or a local client that supports MCP.">
			{#snippet control()}<Button href="/mcp?agent=custom">Set up another agent</Button>{/snippet}
		</Row>
		<Row title="Posting accounts" note={summary}>
			{#snippet control()}<Button href="/posting">Manage accounts</Button>{/snippet}
		</Row>
	</Panel>
</div>
