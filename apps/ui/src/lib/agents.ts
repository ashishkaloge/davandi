import type { Status } from './api.ts';

/** Short, because the user reads it in the agent's own window before they send it. */
const PROMPT = 'Help me write a post with Davandi. First check my accounts and what’s scheduled this week. If you don’t have its tools, tell me to connect you at the bottom of Davandi’s Create page.';
const prompt = encodeURIComponent(PROMPT);

/**
 * The two agents that Davandi can set up with one line. Both apps only fill in the prompt and never send it:
 * https://claude.com/docs/desktop/deep-links.md and https://learn.chatgpt.com/docs/reference/commands
 */
export const AGENTS = [
	{ id: 'claude', label: 'Claude', add: 'claude mcp add --scope user davandi --', open: `claude://code/new?q=${prompt}` },
	{ id: 'codex', label: 'Codex', add: 'codex mcp add davandi --', open: `codex://new?prompt=${prompt}` }
] as const;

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
export function connectLine(agent: (typeof AGENTS)[number], status: Status | null, port: string) {
	const { command, args, env } = server(status, port, agent.id);
	const set = env ? ['/usr/bin/env', ...Object.entries(env).map(([key, value]) => quote(key + '=' + value))] : [];
	return [agent.add, ...set, quote(command), ...args].join(' ');
}
