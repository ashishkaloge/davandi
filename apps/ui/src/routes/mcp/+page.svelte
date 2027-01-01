<script lang="ts">
	import { page } from '$app/state';
	import { Button, Command, Input, Panel, Row, Segmented } from '@davandi/ui/primitives';
	import { AGENTS, connectLine, cursorLink, quote, server } from '#lib/agents.ts';
	import PlainPage from '#lib/PlainPage.svelte';
	import { app } from '#lib/state.svelte.ts';

	const agents = [...AGENTS.map((a) => ({ value: a.id, label: a.label })), { value: 'custom', label: 'Another agent' }];
	let selected = $derived(agents.find((a) => a.value === page.url.searchParams.get('agent'))?.value ?? 'claude');
	let custom = $state('local');
	const profile = $derived(selected === 'custom' ? custom.trim() : selected);
	const valid = $derived(profile !== 'davandi' && /^[a-z](?:[a-z0-9_-]{0,30}[a-z0-9])?$/.test(profile));
	const known = $derived(AGENTS.find((a) => a.id === selected));
	const setup = $derived(app.agentSetup);
</script>

<PlainPage note="Connect each agent once. Its first Davandi request starts the app quietly if needed. Keep your computer awake for scheduled posts.">
	<Panel>
		<Segmented label="Agent" options={agents} value={selected} onchange={(value) => (selected = value)} />
		{#if selected === 'custom'}
			<Row title="Agent profile" note="Give each local client a distinct name so it can use its own accounts.">
				<Input label="Agent profile" bind:value={custom} maxlength={32} spellcheck={false} autocapitalize="none"
					error={valid ? '' : 'Start with a lowercase letter. Use up to 32 letters or numbers, with hyphens or underscores between them.'} />
			</Row>
		{/if}
		{#if !setup}
			<p class="text-ink-2">Agent setup will appear once Davandi can confirm its location.</p>
		{:else if valid}
			{const config = $derived(JSON.stringify({ mcpServers: { davandi: server(setup, page.url.port, profile) } }))}
			{#if known?.add}
				<Row title="Run once in Terminal" note="For an existing connection, update its arguments. Omit --start-on-use and its port for manual startup.">
					<Command label={`the ${known.label} line`} text={connectLine(known, setup, page.url.port)} />
				</Row>
			{:else if known}
				<Row title={`Add it to ${known.label}`} note={`${known.label} opens, shows the command and asks before it adds Davandi.`}>
					{#snippet control()}<Button href={cursorLink(setup, page.url.port)}>Open {known.label}</Button>{/snippet}
				</Row>
				<Row title="Or add it yourself" note={`Merge the davandi entry into mcpServers in ${known.file}.`}>
					<Command label="the MCP configuration" text={config} />
				</Row>
			{:else}
				<Row title="Local MCP server" note="Use the command and arguments below in a client that supports stdio. For JSON settings, merge the davandi entry into your existing servers.">
					<Command label="the MCP configuration" text={config} />
				</Row>
			{/if}
			<Row title="Posting accounts" note={`Choose the accounts for the “${profile}” profile and set your approval preferences.`}>
				{#snippet control()}<Button href={`/posting?agent=${profile}`}>Choose accounts</Button>{/snippet}
			</Row>
		{/if}
	</Panel>
	<Panel>
		<Row title="Check the connection" note="Open a new chat and ask “Which posting accounts can I use in Davandi, and what’s scheduled this week?”" />
		{#if known?.open && setup}
			<details>
				<summary class="cursor-pointer font-medium">Davandi’s writing skill for Claude and Codex</summary>
				<p class="mt-2 text-ink-2">Your agent offers it in a chat about posts until you say yes or no. This line adds it too. It’s a file of yours, so change the tone and formats as you like.</p>
				<div class="mt-3"><Command label="the skill line" text={`${quote(setup.program)} skills install`} /></div>
			</details>
		{/if}
	</Panel>
</PlainPage>
