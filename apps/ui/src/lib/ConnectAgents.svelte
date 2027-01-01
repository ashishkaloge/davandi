<script lang="ts">
	import { page } from '$app/state';
	import { Button, Command } from '@davandi/ui/primitives';
	import { AGENTS, connectLine } from './agents.ts';
	import { app } from './state.svelte.ts';

	const [first, others] = [AGENTS.filter((a) => a.open), AGENTS.filter((a) => !a.open)];
	const setup = $derived(app.agentSetup);
</script>

<!-- At the end of Create, so that it's there for a new user and out of the way for everyone else. -->
<section aria-label="Connect your agent" class="grid gap-4 @min-[43rem]:grid-cols-2 @min-[43rem]:gap-6">
	{#if setup}
		{#each first as agent (agent.id)}
			<div class="min-w-0 rounded-large bg-panel p-5">
				<h2 class="text-lg font-semibold">Connect {agent.label}</h2>
				<p class="mt-0.5 mb-3 text-ink-2">Run this once in Terminal, then start a new chat.</p>
				<Command label={`the ${agent.label} line`} text={connectLine(agent, setup, page.url.port)} />
			</div>
		{/each}
	{:else}
		<p class="text-ink-2 @min-[43rem]:col-span-2">Agent setup will appear once Davandi can confirm its location.</p>
	{/if}
	<p class="text-ink-2 @min-[43rem]:col-span-2">
		Davandi works with {others.map((a) => a.label).join(', ')} and other agents too. <Button variant="inline" href="/overview">Connect another agent</Button>
	</p>
</section>
