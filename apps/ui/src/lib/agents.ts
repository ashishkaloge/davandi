import type { Status } from './api.ts';

/** Short, because the user reads it in the agent's own window before they send it. */
const PROMPT = 'Help me write a post with Davandi. First check my accounts and what’s scheduled this week. If you don’t have its tools, tell me to connect you at the bottom of Davandi’s Create page.';
const prompt = encodeURIComponent(PROMPT);

export interface Agent {
	/** Also its profile in Davandi */
	id: string;
	label: string;
	/** Where the user finds it */
	where: string;
	/** Its own command that adds a server, up to the program */
	add?: string;
	/** Its settings file, for one that has no such command */
	file?: string;
	/** Opens it with the prompt typed in. Only for one whose maker says that it never sends by itself. */
	open?: string;
}

/**
 * The agents that Davandi knows how to set up. Each line is from its maker's own guide:
 * https://claude.com/docs/desktop/deep-links.md, https://learn.chatgpt.com/docs/reference/commands,
 * https://geminicli.com/docs/tools/mcp-server/, https://docs.grok.com/build/agents-window/mcp (Cursor),
 * https://docs.grok.com/build/features/mcp-servers, https://antigravity.google/docs/mcp/,
 * https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers and
 * https://opencode.ai/docs/mcp-servers/
 */
export const AGENTS: Agent[] = [
	{ id: 'claude', label: 'Claude', where: 'Claude Code, in the app or Terminal', add: 'claude mcp add --scope user davandi --', open: `claude://code/new?q=${prompt}` },
	{ id: 'codex', label: 'Codex', where: 'Codex, in the app or Terminal', add: 'codex mcp add davandi --', open: `codex://new?prompt=${prompt}` },
	{ id: 'gemini', label: 'Gemini', where: 'Gemini CLI', add: 'gemini mcp add -s user davandi' },
	{ id: 'cursor', label: 'Cursor', where: 'The Cursor editor', file: '~/.cursor/mcp.json' },
	{ id: 'copilot', label: 'Copilot', where: 'GitHub Copilot CLI', add: 'copilot mcp add davandi --' },
	{ id: 'grok', label: 'Grok', where: 'Grok in Terminal', add: 'grok mcp add davandi --' },
	{ id: 'antigravity', label: 'Antigravity', where: 'Google Antigravity', add: 'agy mcp add davandi --' },
	{ id: 'opencode', label: 'OpenCode', where: 'OpenCode in Terminal', add: 'opencode mcp add davandi --global --' }
];

export const agentName = (id: string) => AGENTS.find((a) => a.id === id)?.label ?? id;

export const quote = (s: string) => /^[\w@%+=:,./-]+$/.test(s) ? s : `'${s.replaceAll("'", `'\\''`)}'`;

/** How an agent starts Davandi. It has to open the same data as this dashboard, on the same port. */
export function server(status: Status | null, port: string, profile: string) {
	const dir = status?.data_dir;
	return {
		command: status?.program ?? '',
		args: ['mcp', '--agent', profile, '--start-on-use', port || '4747'],
		env: dir ? { DAVANDI_DATA_DIR: dir, ...(status?.isolated_home ? { HOME: dir } : {}) } : undefined
	};
}

/** The same as one line for Terminal. */
export function connectLine(agent: Agent, status: Status | null, port: string) {
	const { command, args, env } = server(status, port, agent.id);
	const set = env ? ['/usr/bin/env', ...Object.entries(env).map(([key, value]) => quote(key + '=' + value))] : [];
	// Gemini needs the program before the two dashes, and everyone else after them.
	const dashes = agent.add?.endsWith(' --') ? [] : ['--'];
	return [agent.add, ...set, quote(command), ...dashes, ...args].join(' ');
}

/** Cursor's own link. It shows the command and asks before it adds anything. */
export function cursorLink(status: Status | null, port: string) {
	const bytes = new TextEncoder().encode(JSON.stringify(server(status, port, 'cursor')));
	const config = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(''));
	return `cursor://anysphere.cursor-deeplink/mcp/install?name=davandi&config=${encodeURIComponent(config)}`;
}
