<script lang="ts">
	import { page } from '$app/state';
	import { Button, Command, Input, Panel, Row, Segmented } from '@davandi/ui/primitives';
	import PlainPage from '#lib/PlainPage.svelte';
	import { app } from '#lib/state.svelte.ts';

	const agents = [
		{ value: 'claude', label: 'Claude Code' },
		{ value: 'codex', label: 'Codex' },
		{ value: 'gemini', label: 'Gemini' },
		{ value: 'antigravity', label: 'Antigravity' },
		{ value: 'custom', label: 'Custom' }
	];
	let selected = $derived(agents.find((a) => a.value === page.url.searchParams.get('agent'))?.value ?? 'claude');
	let custom = $state('local');
	const profile = $derived(selected === 'custom' ? custom.trim() : selected);
	const valid = $derived(profile !== 'davandi' && /^[a-z](?:[a-z0-9_-]{0,30}[a-z0-9])?$/.test(profile));
	const cli = $derived(selected === 'claude' || selected === 'codex');

	// Both setup methods must open the same database as this dashboard.
	const quote = (s: string) => /^[\w@%+=:,./-]+$/.test(s) ? s : `'${s.replaceAll("'", `'\\''`)}'`;
	const program = $derived(app.status?.program ?? '');
	const dir = $derived(app.status?.data_dir);
	const env = $derived(dir ? { DAVANDI_DATA_DIR: dir, ...(app.status?.isolated_home ? { HOME: dir } : {}) } : undefined);
	const command = $derived(env
		? ['/usr/bin/env', ...Object.entries(env).map(([key, value]) => quote(key + '=' + value)), quote(program)].join(' ')
		: quote(program));
	const args = $derived(['mcp', '--agent', profile, '--start-on-use', page.url.port || '4747']);
	const setup = $derived(selected === 'claude' ? 'claude mcp add --scope user davandi --' : 'codex mcp add davandi --');
	const config = $derived(JSON.stringify({
		mcpServers: { davandi: { command: program, args, env } }
	}));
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
		{#if valid}
			{#if cli}
				<Row title="Run once in Terminal" note="For an existing connection, update its arguments. Omit --start-on-use and its port for manual startup.">
					<Command label={selected === 'claude' ? 'the Claude Code line' : 'the Codex line'} text={`${setup} ${command} ${args.join(' ')}`} />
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
		{#if cli}
			<details>
				<summary class="cursor-pointer font-medium">Optional writing skill for Claude Code and Codex</summary>
				<div class="mt-3"><Command label="the skill line" text={`${quote(program)} skills install`} /></div>
			</details>
		{/if}
	</Panel>
</PlainPage>
