// Draws the real pages with answers made up here, and checks what a reader would see.
import { createRawSnippet, flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { Overview, Post, Status, Version, YouTube } from './lib/api.ts';

vi.mock('$app/state', () => import('./test-page.svelte.ts'));
vi.mock('$app/navigation', () => ({ afterNavigate: () => {}, beforeNavigate: () => {}, goto: vi.fn() }));

import Layout from './routes/+layout.svelte';
import Create from './routes/+page.svelte';
import Home from './routes/overview/+page.svelte';
import Activity from './routes/activity/+page.svelte';
import Appearance from './routes/appearance/+page.svelte';
import General from './routes/general/+page.svelte';
import GitHub from './routes/github/+page.svelte';
import Mcp from './routes/mcp/+page.svelte';
import Notifications from './routes/notifications/+page.svelte';
import Approve from './routes/approve/+page.svelte';
import Bluesky from './routes/bluesky/+page.svelte';
import Instagram from './routes/instagram/+page.svelte';
import Facebook from './routes/facebook/+page.svelte';
import LinkedIn from './routes/linkedin/+page.svelte';
import Posting from './routes/posting/+page.svelte';
import AccountHealth from './routes/posting/AccountHealth.svelte';
import RepoPage from './routes/repo/[owner]/[name]/+page.svelte';
import Repos from './routes/repos/+page.svelte';
import Schedule from './routes/schedule/+page.svelte';
import Threads from './routes/threads/+page.svelte';
import XPage from './routes/x/+page.svelte';
import YouTubePage from './routes/youtube/+page.svelte';
import { load as oldSettings } from './routes/settings/[...rest]/+page.ts';
import themes from '../../../libs/ui/src/styles/themes.css?raw';
import GitHubConnection from './lib/GitHubConnection.svelte';
import YouTubeConnection from './lib/YouTubeConnection.svelte';
import lengths from '../../../libs/posting/lengths.json';
import { COUNT } from './lib/count.ts';
import { page } from './test-page.svelte.ts';
import { posts } from './lib/posts.svelte.ts';
import { app } from './lib/state.svelte.ts';

const status: Status = {
	version: '0', updates: { on: true, checked_at: null, available: null }, login: 'me', has_key: true, can_save_key: true, key_expires: null, last_sync: '2026-12-26T09:00:00Z',
	last_error: null, traffic_since: null, next_sync: null, syncing: false, youtube: { connected: false, channel: null, last_sync: null, last_error: null, sign_in_problem: null, signed_out: false, deleted_after: null }, starts_at_login: false, program: '/Users/me/my apps/davandi', can_notify: true,
	notifications: { stars: false, issues: false, weekly: false, problems: true, key_expiry: true, posts: true }, problems: [], data_file: '/x'
};
const none = { count: null, days_recorded: 0 };
const overview: Overview = {
	summary: 'This week: 1 new star.',
	views: { last_7_days: { count: 0, days_recorded: 7 }, previous_7_days: none, today_so_far: 0 },
	clones: { last_7_days: none, previous_7_days: none, today_so_far: null },
	stars: { total: 1, new_last_7_days: 1 },
	forks: { total: 0, new_last_7_days: 0 },
	weeks: [
		{ from: '2026-12-12', to: '2026-12-18', views: none, clones: none, still_on_github: true },
		{ from: '2026-12-19', to: '2026-12-25', views: { count: 0, days_recorded: 7 }, clones: none, still_on_github: true }
	],
	days: [
		{ day: '2026-12-24', views: null, clones: null, still_on_github: true },
		{ day: '2026-12-25', views: 0, clones: null, still_on_github: true }
	],
	repos: [],
	visitor_sources_last_14_days: [],
	traffic_since: null,
	recent_activity: [
		{ repo: 'me/one', kind: 'issue', at: '2026-12-25T00:00:00Z', count: 1, key: '3', actor: 'x', title: '<img src=x onerror=alert(1)>', state: 'open' }
	]
};

const format = (platform: string, name: string, more = {}) => ({
	platform, format: name.toLowerCase(), platform_name: { linkedin: 'LinkedIn', github: 'GitHub', youtube: 'YouTube', threads: 'Threads', x: 'X', bluesky: 'Bluesky', instagram: 'Instagram', facebook: 'Facebook' }[platform], name, shown: true, count: 'units',
	title: null, text: 3000, needs_text: true, comments: 3, comment: 1250, media: 'picture', pictures: 1, largest: null, fetches: 'nothing', topic: false, audience: false, cover: false, repo: false, ...more
});
const rules = {
	formats: [
		format('github', 'Release', { title: 200, comments: 0, media: 'none', repo: true }), format('youtube', 'Video', { title: 100, media: 'needs_video', comments: 0, audience: true, cover: true }),
		format('linkedin', 'Post', { pictures: 4 }), format('threads', 'Post', { text: 20, comment: 20, media: 'none', fetches: 'pictures', topic: true, count: 'emoji_bytes' }), format('x', 'Post', { text: 280, media: 'none', count: 'weighted' }),
		format('bluesky', 'Post', { text: 300, pictures: 4, largest: 2_000_000, count: 'seen' }),
		format('youtube', 'Short', { title: 100, media: 'needs_video', comments: 0, audience: true }), format('instagram', 'Post', { text: 2200, needs_text: false, media: 'needs_picture', fetches: 'jpegs' }),
		format('instagram', 'Reel', { text: 2200, needs_text: false, media: 'needs_video' }), format('instagram', 'Story', { text: 0, comments: 0, media: 'needs_either', shown: false }),
		format('facebook', 'Post', { text: 63_206, pictures: 4 }), format('facebook', 'Reel', { text: 63_206, needs_text: false, media: 'needs_video' })
	],
	publishers: ['youtube', 'linkedin', 'threads', 'x', 'bluesky', 'instagram', 'facebook'], connected: [], accounts: {}, only_here: false, daily_limit: 5, files: { folder: '/Users/me/Davandi/posts', problems: [] }
};

let answers: Record<string, unknown>;
let shown: object[] = [];

async function show(Page: Component<any>, props = {}) {
	shown.push(mount(Page, { target: document.body, props }));
	await vi.waitFor(() => {
		flushSync();
		expect(document.body.textContent).not.toContain('Loading…');
	});
	return document.body.textContent ?? '';
}

// The simulated page has no dialogs of its own.
HTMLDialogElement.prototype.showModal ??= function () { this.open = true; };
HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event('close')); };

beforeEach(() => {
	localStorage.clear();
	page.url = new URL('http://localhost/');
	page.params = {};
	app.addingKey = false;
	answers = { '/api/status': status, '/api/overview': overview, '/api/repos': [] };
	answers['/api/posting'] = rules;
	answers['/api/posts'] = [];
	app.status = null;
	app.offline = '';
	app.repos = [];
	posts.list = [];
	posts.rules = null;
	history.replaceState(null, '', '/');
	vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} });
	vi.stubGlobal('fetch', async (url: string) => new Response(JSON.stringify(answers[url.split('?')[0]!])));
});
afterEach(() => {
	for (const s of shown) unmount(s);
	shown = [];
	document.body.innerHTML = '';
});

test('a missing number says so, and a zero stays a zero', async () => {
	app.status = status;
	await show(GitHub);
	const tile = (name: string) =>
		[...document.querySelectorAll('dt')].find((p) => p.textContent === name)!.parentElement!.textContent;
	expect(tile('Views this week')).toContain('0');
	expect(tile('Views this week')).not.toContain('No data');
	expect(tile('Clones this week')).toContain('No data');
	document.querySelector<HTMLElement>('[title="Views per day, as a table"]')!.click();
	flushSync();
	const rows = [...document.querySelector('table')!.querySelectorAll('tbody tr')].map((r) => r.textContent!.replace(/\s+/g, ' '));
	expect(rows[0]).toMatch(/0 ?$/);
	expect(rows[1]).toContain('No data');
});

test("other people's text is shown as text", async () => {
	app.status = status;
	await show(GitHub);
	expect(document.querySelector('img')).toBeNull();
	expect(document.body.textContent).toContain('<img src=x');
});

test('Show older passes the whole activity cursor and keeps both rows with the same time', async () => {
	const row = overview.recent_activity[0]!;
	const cursor = JSON.stringify({ at: row.at, repo_id: 5, kind: row.kind, group_key: '3&2+1' });
	const queries: URLSearchParams[] = [];
	vi.stubGlobal('fetch', async (url: string) => {
		queries.push(new URL(url, page.url).searchParams);
		return Response.json([queries.length === 1 ? { ...row, next_cursor: cursor } : { ...row, key: '2' }]);
	});
	const older = () => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Show older');
	await show(Activity);
	await vi.waitFor(() => (flushSync(), expect(older()).toBeTruthy()));
	older()!.click();
	await vi.waitFor(() => (flushSync(), expect(document.querySelectorAll('ul li')).toHaveLength(2)));
	expect(queries).toHaveLength(2);
	expect(queries[1]!.get('cursor')).toBe(cursor);
	expect(queries[1]!.has('before')).toBe(false);
	expect(older()).toBeUndefined();
});

const inLayout = () =>
	shown.push(mount(Layout, { target: document.body, props: { children: createRawSnippet(() => ({ render: () => '<i>page</i>' })) } }));
const named = (name: string) => document.querySelector<HTMLElement>(`[aria-label="${name}"]`)!;

test("without a key, GitHub's page asks for one and nothing more", async () => {
	app.status = { ...status, has_key: false, login: null, last_sync: null };
	shown.push(mount(GitHub, { target: document.body }));
	flushSync();
	expect(document.querySelectorAll('ol > li')).toHaveLength(3);
	expect(document.querySelector('input')?.type).toBe('password');
	const link = new URL([...document.querySelectorAll('a')].find((a) => a.textContent?.includes('Create a key'))!.href);
	expect(link.origin + link.pathname).toBe('https://github.com/settings/personal-access-tokens/new');
	const asked = Object.fromEntries([...link.searchParams].filter(([k]) => !['name', 'description', 'expires_in'].includes(k)));
	expect(asked).toEqual({ administration: 'read', contents: 'read', issues: 'read' });
});

test('collapsing the desktop sidebar keeps the frame, logo and navigation', () => {
	inLayout();
	flushSync();
	const sidebar = document.querySelector('#sidebar')!;
	const frame = document.querySelector('#sheet')!.className;
	const links = [...sidebar.querySelectorAll('a')].map((a) => a.getAttribute('href'));
	named('Collapse sidebar').click();
	flushSync();
	expect(named('Expand sidebar').getAttribute('aria-expanded')).toBe('false');
	expect(document.querySelector('#sheet')!.className).toBe(frame);
	expect(sidebar.querySelector('img[src="/icon.svg"]')).toBeTruthy();
	expect([...sidebar.querySelectorAll('a')].map((a) => a.getAttribute('href'))).toEqual(links);
	for (const link of sidebar.querySelectorAll<HTMLAnchorElement>('a:not(:has(img))')) {
		expect(link.querySelector('svg')).toBeTruthy();
		expect(link.title).toBe(link.textContent?.trim());
	}
	expect(localStorage.getItem('sidebar')).toBe('closed');
	named('Expand sidebar').click();
	flushSync();
	expect(named('Collapse sidebar').getAttribute('aria-expanded')).toBe('true');
	expect(localStorage.getItem('sidebar')).toBe('open');
});

test('the sidebar keeps the distinct GitHub and YouTube marks on the agent overview', async () => {
	answers['/api/status'] = off;
	app.status = off;
	inLayout();
	await show(Home);
	const marks = new Set<string>();
	for (const label of ['GitHub', 'YouTube']) {
		const link = document.querySelector('#sidebar a[href="/' + label.toLowerCase() + '"]')!;
		const mark = (parent: Element) => parent.querySelector('svg.brand-icon[aria-hidden="true"] path')?.getAttribute('d');
		const path = mark(link);
		expect(path).toBeTruthy();
		marks.add(path!);
	}
	expect(marks.size).toBe(2);
});

test('one text link opens a Settings sidebar beside the selected section', () => {
	inLayout();
	flushSync();
	const sidebar = document.querySelector('#sidebar')!;
	const link = sidebar.querySelector('a[href="/settings"]')!;
	expect(link.textContent?.trim()).toBe('Settings');
	expect(link.querySelector('svg, img')).toBeNull();
	expect([...sidebar.querySelectorAll('a')].at(-1)).toBe(link);
	const paths = ['/general', '/appearance', '/posting', '/notifications', '/mcp'];
	for (const path of paths) {
		page.url = new URL(path, 'http://localhost');
		flushSync();
		expect(sidebar.querySelector('a[aria-current]')).toBe(link);
		expect(document.querySelector('h1')?.textContent).toBe('Settings');
		const nav = document.querySelector('main > nav[aria-label="Settings"]')!;
		const selected = nav.querySelector('a[aria-current="page"]')!;
		expect(nav.nextElementSibling?.querySelector('h2')?.textContent).toBe(selected.textContent?.trim());
		expect(nav.querySelectorAll('a svg[aria-hidden="true"]')).toHaveLength(5);
		expect([...nav.querySelectorAll('a')].map((a) => a.getAttribute('href'))).toEqual(paths);
		expect(selected.getAttribute('href')).toBe(path);
		expect(sidebar.querySelector('a[href="' + path + '"]')).toBeNull();
	}
	page.url = new URL('http://localhost/');
	flushSync();
	expect(document.querySelector('main nav[aria-label="Settings"]')).toBeNull();
});

test('removing the key asks first', async () => {
	const sent: string[] = [];
	const answer = fetch;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (init?.method) sent.push(`${init.method} ${url}`);
		return answer(url);
	});
	app.status = status;
	shown.push(mount(GitHubConnection, { target: document.body }));
	flushSync();
	const press = (text: string) => {
		[...document.querySelectorAll('button')].filter((b) => b.textContent?.trim() === text).at(-1)!.click();
		flushSync();
	};
	press('Remove');
	expect(document.querySelector('dialog[open]')?.textContent).toContain('Everything saved so far stays');
	press('Keep it');
	expect(document.querySelector('dialog[open]')).toBeNull();
	expect(sent).toEqual([]);
	press('Remove');
	press('Remove key');
	await vi.waitFor(() => expect(sent).toEqual(['DELETE /api/key']));
});

test('a theme and a font apply at once and are remembered', () => {
	app.status = status;
	shown.push(mount(Appearance, { target: document.body }));
	flushSync();
	document.querySelector<HTMLInputElement>('input[value="indigo"]')!.click();
	document.querySelector<HTMLInputElement>('input[value="inter"]')!.click();
	expect({ ...document.documentElement.dataset }).toMatchObject({ color: 'indigo', font: 'inter' });
	expect([localStorage.getItem('color'), localStorage.getItem('font')]).toEqual(['indigo', 'inter']);
	// Every choice has colors or a face of its own behind it.
	for (const input of document.querySelectorAll<HTMLInputElement>('input[type="radio"]')) expect(themes).toContain(`='${input.value}']`);
});

test('the line for Claude quotes a path with a space', () => {
	app.status = status;
	shown.push(mount(Mcp, { target: document.body }));
	flushSync();
	expect(document.body.textContent).toContain("claude mcp add --scope user davandi -- '/Users/me/my apps/davandi' mcp --agent claude --start-on-use 4747");
});

test('each notification has its own switch', async () => {
	const sent: unknown[] = [];
	const answer = fetch;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (init?.method) sent.push([init.method, url, init.body && JSON.parse(String(init.body))]);
		return answer(url);
	});
	app.status = status;
	shown.push(mount(Notifications, { target: document.body }));
	flushSync();
	const on = (name: string) => named(name).getAttribute('aria-checked');
	expect([on('New stars'), on('Updates stop')]).toEqual(['false', 'true']);
	named('New stars').click();
	await vi.waitFor(() => expect(sent).toEqual([['PUT', '/api/notifications', { kind: 'stars', on: true }]]));
});

const numbers = { views: 71, minutes_watched: 142, likes: 5, comments: 1, shares: 2, subscribers_gained: 3, subscribers_lost: 1 };
const youtube: YouTube = {
	channel: { id: 'UC1', title: 'My channel', subscribers: 1230, total_views: 5000, videos: 2 },
	last_7_days: { from: '2026-12-17', to: '2026-12-23', ...numbers },
	previous_7_days: { from: '2026-12-10', to: '2026-12-16', ...numbers, views: 64 },
	days: [{ period: '2026-12-22', ...numbers, views: 0 }, { period: '2026-12-23', ...numbers, views: 9 }],
	months: [],
	latest_videos: [{ id: 'a&b', title: '<img src=x onerror=alert(1)>', published_at: '2026-12-20T10:00:00Z', privacy: 'unlisted', views: 12, likes: 3, comments: null }],
	most_watched_last_28_days: [{ name: 'gone', title: null, views: 40, minutes_watched: 80 }],
	viewers_came_from_last_28_days: [{ name: 'YT_SEARCH', title: null, views: 40, minutes_watched: 80 }]
};
const joined = { ...status, youtube: { ...status.youtube, connected: true, channel: youtube.channel, last_sync: '2026-12-26T09:00:00Z' } };

test('Overview focuses on agent setup even when both reports are available', async () => {
	app.status = joined;
	const text = await show(Home);
	expect(text).toContain('Connect Claude');
	expect(text).toContain('Connect Codex');
	expect(text).not.toContain('Latest videos');
	expect(document.querySelector('a[href="/posting"]')).toBeTruthy();
});

test("the YouTube page shows YouTube's own numbers, and other people's titles as text", async () => {
	answers['/api/youtube'] = youtube;
	app.status = joined;
	const text = await show(YouTubePage);
	expect(text).toContain('64 the 7 days before');
	expect(text).toContain('3 joined, 1 left');
	expect(text).toContain('2 h 22 min');
	expect(text).toContain('YouTube search');
	expect(text).toContain('A video that is gone');
	expect(text).toContain('<img src=x');
	expect(document.querySelector('img')).toBeNull();
	expect(document.querySelector('a[href*="youtube.com/watch"]')!.getAttribute('href')).toBe('https://www.youtube.com/watch?v=a%26b');
});

test('expired YouTube data leaves sign-in and disconnect available without a first sync', async () => {
	app.status = { ...status, youtube: { ...status.youtube, connected: true, signed_out: true } };
	const text = await show(YouTubePage);
	expect(text).toContain('The saved YouTube numbers were removed');
	expect(text).toContain('Sign in again');
	expect(text).toContain('Disconnect');
	expect(text).not.toContain('Reading your channel');
});

test('YouTube can be connected before GitHub, and only with the right file', async () => {
	page.url = new URL('http://localhost/youtube?problem=declined');
	app.status = { ...status, has_key: false, login: null, last_sync: null };
	shown.push(mount(YouTubePage, { target: document.body }));
	flushSync();
	expect(document.body.textContent).toContain("Google wasn't given a yes");
	expect(document.querySelectorAll('ol > li')).toHaveLength(3);
	const input = document.querySelector<HTMLInputElement>('input[type="file"]')!;
	Object.defineProperty(input, 'files', { value: [new File(['{"web":{}}'], 'client_secret.json')] });
	input.dispatchEvent(new Event('change', { bubbles: true }));
	await vi.waitFor(() => expect(document.body.textContent).toContain("isn't the file for a desktop app"));
	page.url = new URL('http://localhost/');
});

test('disconnecting YouTube says that its numbers go', async () => {
	const sent: string[] = [];
	const answer = fetch;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (init?.method) sent.push(`${init.method} ${url}`);
		return answer(url);
	});
	app.status = joined;
	shown.push(mount(YouTubeConnection, { target: document.body }));
	flushSync();
	const press = (text: string) => {
		[...document.querySelectorAll('button')].filter((b) => b.textContent?.trim() === text).at(-1)!.click();
		flushSync();
	};
	press('Disconnect');
	expect(document.querySelector('dialog[open]')?.textContent).toContain('deletes every YouTube number');
	expect(sent).toEqual([]);
	answers['/api/youtube'] = {};
	press('Disconnect and delete');
	await vi.waitFor(() => expect(sent).toEqual(['DELETE /api/youtube']));
});

// ---- One layout ----

const off = { ...status, has_key: false, login: null, last_sync: null };
const repo = { name: 'me/one', description: null, private: false, fork: false, archived: false, stars: 1, forks: 0, pinned: true, visible: true, visitors_14d: 1, cloners_14d: 1 };
const repoRow = { ...repo, views_last_7_days: none, clones_last_7_days: none, new_stars_last_7_days: 0, views_per_day_last_14_days: [] };

test('All repos and the sidebar share the same rows and pin switches', async () => {
	const requests = vi.fn(fetch);
	vi.stubGlobal('fetch', requests);
	answers['/api/repos'] = [repoRow];
	inLayout();
	const pinned = () => document.querySelector('#sidebar a[href="/repo/me/one"]');
	await vi.waitFor(() => (flushSync(), expect(pinned()).toBeTruthy()));
	await show(Repos);
	const pin = named('Show one in the sidebar');
	expect(pin.getAttribute('aria-checked')).toBe('true');
	pin.click();
	flushSync();
	expect(pin.getAttribute('aria-checked')).toBe('false');
	expect(pinned()).toBeNull();
	expect(requests).toHaveBeenCalledWith('/api/repos/me/one/pin', expect.objectContaining({ method: 'PUT', body: '{"pinned":false}' }));
	expect(requests.mock.calls.filter(([url]) => url === '/api/repos')).toHaveLength(1);
});

test('an empty list is loaded once, even when polls overlap, until GitHub updates', async () => {
	const requests = vi.fn(fetch);
	vi.stubGlobal('fetch', requests);
	const reads = () => requests.mock.calls.filter(([url]) => url === '/api/repos').length;
	await Promise.all([app.poll(), app.poll()]);
	expect(await show(Repos)).toContain('No repos yet.');
	answers['/api/status'] = joined;
	await app.poll();
	flushSync();
	expect(reads()).toBe(1);

	answers['/api/status'] = { ...joined, last_sync: '2026-12-26T10:00:00Z' };
	answers['/api/repos'] = [repoRow];
	await app.poll();
	await app.poll();
	flushSync();
	expect(reads()).toBe(2);
	expect(document.querySelector('table a')?.textContent).toBe('one');
});

test('a failed sync can add repos and removing the key keeps the saved rows', async () => {
	answers['/api/status'] = { ...status, syncing: true };
	await app.poll();
	answers['/api/status'] = { ...status, last_error: 'Stopped early' };
	answers['/api/repos'] = [repoRow];
	await app.poll();
	expect(app.repos).toEqual([repoRow]);
	answers['/api/status'] = { ...status, has_key: false, login: null };
	await app.poll();
	expect(app.github).toBe('on');
	expect(app.repos).toEqual([repoRow]);
});

const STATES: Record<string, Status> = {
	'nothing connected': off,
	'only GitHub': status,
	'only YouTube': { ...off, youtube: joined.youtube },
	both: joined,
	'first updates running': { ...status, last_sync: null, syncing: true, youtube: { ...status.youtube, connected: true } },
	'both in trouble': { ...status, last_error: 'no', youtube: { ...joined.youtube, signed_out: true, deleted_after: '2027-01-20T00:00:00Z' } }
};
const PLACES: [string, Component<any>, Record<string, string>?][] = [
	['/', Create], ['/schedule', Schedule], ['/approve', Approve], ['/overview', Home], ['/linkedin', LinkedIn], ['/threads', Threads], ['/x', XPage], ['/bluesky', Bluesky], ['/instagram', Instagram], ['/facebook', Facebook], ['/posting', Posting], ['/github', GitHub], ['/repo/me/one', RepoPage, { owner: 'me', name: 'one' }], ['/repos', Repos], ['/activity', Activity],
	['/youtube', YouTubePage], ['/notifications', Notifications], ['/mcp', Mcp], ['/general', General], ['/appearance', Appearance]
];
/** The parts around a page, as the very same elements with the very same classes. */
function shell() {
	const sidebar = document.querySelector('#sidebar')!;
	const sheet = document.querySelector('#sheet')!;
	const header = sheet.querySelector(':scope > header')!;
	const main = sheet.querySelector(':scope > main')!;
	const content = main.querySelector(':scope > div')!;
	const parts = [sidebar.parentElement!, sidebar, sheet, header, header.querySelector('h1')!, header.querySelector('[role="status"]')!, main, content, content.firstElementChild!, ...header.querySelectorAll(':scope > button')];
	return {
		elements: [...parts, ...sidebar.querySelectorAll('a')],
		classes: parts.map((p) => p.className),
		// The mark on the current place may change colors, and nothing that takes room.
		links: [...sidebar.querySelectorAll('a')].map((a) => `${a.getAttribute('href')} ${a.className.split(' ').filter((c) => !/^(hover:)?(bg|text|shadow)-/.test(c)).join(' ')}`),
		notices: content.firstElementChild!.textContent
	};
}

test('every page has the same layout around it, connected or not', async () => {
	Object.assign(answers, {
		'/api/youtube': youtube, '/api/activity': overview.recent_activity,
		'/api/repos/me/one': { ...overview, repo, open_issues: 0, commits_per_week: [], stars_by_week: [], problems: [] }
	});
	const around = new Set<string>();
	for (const [state, s] of Object.entries(STATES)) {
		answers['/api/status'] = s;
		answers['/api/repos'] = s.has_key && s.last_sync ? [repoRow] : [];
		app.status = null;
		app.repos = [];
		page.url = new URL('http://localhost/');
		const layout = mount(Layout, { target: document.body, props: { children: createRawSnippet(() => ({ render: () => '<div id="slot"></div>' })) } });
		await vi.waitFor(() => (flushSync(), expect(document.querySelector('#slot')).toBeTruthy()));
		const first = shell();
		around.add(JSON.stringify(first.classes));
		for (const [path, Page, params] of [...PLACES, PLACES[0]!]) {
			page.url = new URL(`http://localhost${path}`);
			page.params = params ?? {};
			const inside = mount(Page, { target: document.querySelector('#slot')! });
			await vi.waitFor(() => (flushSync(), expect(document.body.textContent).not.toContain('Loading…')));
			const now = shell();
			expect(document.querySelectorAll('.stage'), state + ' ' + path).toHaveLength(1);
			expect(document.querySelector('.stage')).toBe(document.querySelector('#sheet'));
			expect(now.elements.every((e, i) => e === first.elements[i]) && now.elements.length === first.elements.length, `${state}: ${path} rebuilt the layout`).toBe(true);
			expect([now.classes, now.links, now.notices], `${state}: ${path}`).toEqual([first.classes, first.links, first.notices]);
			expect(document.querySelector('h1')!.textContent, `${state}: ${path} has a heading`).not.toBe('');
			expect(document.querySelectorAll('#sidebar [aria-current]').length, `${state}: ${path} is marked`).toBe(path.startsWith('/repo/') && !s.last_sync ? 0 : path.startsWith('/repo/') && !s.has_key ? 0 : 1);
			expect(document.querySelectorAll('#slot nav, #slot > header, #slot main').length, `${path} brings no layout of its own`).toBe(0);
			void unmount(inside);
			document.querySelector('#slot')!.innerHTML = '';
		}
		void unmount(layout);
		document.body.innerHTML = '';
	}
	expect(around.size, 'connecting something changes no class of the layout').toBe(1);
}, 30_000);

test('the menu counts the posts that wait for a yes, and only those', async () => {
	const entry = () => document.querySelector('#sidebar a[href="/schedule"]')!;
	answers['/api/status'] = { ...status, waiting: 3 };
	shown.push(mount(Layout, { target: document.body, props: { children: createRawSnippet(() => ({ render: () => '<div></div>' })) } }));
	await settled(() => expect(entry().textContent!.trim()).toBe('Schedule 3 waiting for your yes'));
	expect(document.querySelector('#sidebar a[href="/inbox"]')!.textContent!.trim()).toBe('Inbox');
	answers['/api/status'] = { ...status, waiting: 0 };
	await app.poll();
	await settled(() => expect(entry().textContent!.trim()).toBe('Schedule'));
});

test('there is one layout file, and old settings addresses lead to the new places', () => {
	const files = Object.keys(import.meta.glob('./routes/**/+*'));
	expect(files.filter((f) => f.endsWith('.svelte') && !f.endsWith('/+page.svelte'))).toEqual(['./routes/+layout.svelte']);
	expect(files.filter((f) => /[(@]/.test(f))).toEqual([]);
	const to = (rest: string) => {
		try {
			oldSettings({ params: { rest } });
		} catch (e) {
			return (e as { location: string }).location;
		}
	};
	expect(['', 'general', 'appearance', 'notifications', 'mcp', 'github', 'youtube'].map(to)).toEqual([
		'/general', '/general', '/appearance', '/notifications', '/mcp', '/github', '/youtube'
	]);
});

test('Overview links to every agent and keeps setup inputs on their own pages', async () => {
	app.status = off;
	await show(Home);
	expect(document.querySelector('form, input, ol')).toBeNull();
	for (const label of ['Claude', 'Codex', 'Gemini', 'Cursor', 'Copilot', 'Grok', 'Antigravity', 'OpenCode']) {
		const link = document.querySelector('a[href="/mcp?agent=' + label.toLowerCase() + '"]')!;
		expect(link.querySelector('h2')?.textContent?.trim()).toBe('Connect ' + label);
		expect(link.getAttribute('aria-label')).toBe('Connect ' + label);
	}
});

test('MCP settings use the preview database and the selected profile', async () => {
	page.url = new URL('http://localhost:4748/mcp?agent=codex');
	app.status = { ...status, data_dir: '/tmp/Test Preview', isolated_home: true };
	const setup = await show(Mcp);
	expect(setup).toContain("codex mcp add davandi -- /usr/bin/env 'DAVANDI_DATA_DIR=/tmp/Test Preview'");
	expect(setup).toContain("'HOME=/tmp/Test Preview'");
	expect(setup).toContain('mcp --agent codex --start-on-use 4748');
	expect(document.querySelector('a[href="/posting?agent=codex"]')).toBeTruthy();
});

test('Create waits for a program path even when the post editor loads first', async () => {
	app.offline = 'Waiting for Davandi';
	await show(Create);
	const cards = named('Connect your agent');
	expect(cards.textContent).toContain('confirm its location');
	expect(cards.querySelector('code')).toBeNull();
	await app.poll();
	flushSync();
	expect(cards.querySelectorAll('code')).toHaveLength(2);
});

test('MCP setup hides commands and the Cursor installer until the path is known and current', async () => {
	app.status = { ...status, program: '' };
	await show(Mcp);
	expect(document.body.textContent).toContain('confirm its location');
	expect(document.querySelector('code')).toBeNull();
	page.url = new URL('http://localhost/mcp?agent=cursor');
	app.status = status;
	app.offline = 'Waiting for Davandi';
	flushSync();
	expect(document.querySelector('code, a[href^="cursor:"]')).toBeNull();
	await app.poll();
	flushSync();
	expect(document.querySelector('a[href^="cursor:"]')).toBeTruthy();
	expect(document.querySelector('code')?.textContent).toContain(status.program);
});

test('each agent gets a line in the form that its own command takes', async () => {
	app.status = { ...status, data_dir: '/tmp/Test Preview' };
	const env = "/usr/bin/env 'DAVANDI_DATA_DIR=/tmp/Test Preview' '/Users/me/my apps/davandi'";
	const line = async (id: string) => {
		shown.splice(0).forEach((page) => unmount(page));
		page.url = new URL(`http://localhost:4748/mcp?agent=${id}`);
		await show(Mcp);
		return document.querySelector('code')!.textContent;
	};
	const rest = (id: string) => `mcp --agent ${id} --start-on-use 4748`;
	// Gemini takes the program first. Its own code drops a program that comes after the two dashes.
	expect(await line('gemini')).toBe(`gemini mcp add -s user davandi ${env} -- ${rest('gemini')}`);
	expect(await line('copilot')).toBe(`copilot mcp add davandi -- ${env} ${rest('copilot')}`);
	expect(await line('grok')).toBe(`grok mcp add davandi -- ${env} ${rest('grok')}`);
	expect(await line('antigravity')).toBe(`agy mcp add davandi -- ${env} ${rest('antigravity')}`);
	expect(await line('opencode')).toBe(`opencode mcp add davandi --global -- ${env} ${rest('opencode')}`);

	// Cursor has a link instead, which carries the same settings as the file.
	const file = JSON.parse((await line('cursor'))!);
	const link = new URL(document.querySelector<HTMLAnchorElement>('a[href^="cursor:"]')!.href);
	expect(link.searchParams.get('name')).toBe('davandi');
	expect(JSON.parse(atob(link.searchParams.get('config')!))).toEqual(file.mcpServers.davandi);
	expect(file.mcpServers.davandi.args).toEqual(['mcp', '--agent', 'cursor', '--start-on-use', '4748']);
});

test('a new version is news on every page until the user skips it', async () => {
	const available = { version: '9.1.0', current: '0.8.0', url: 'https://github.com/ashishkaloge/davandi/releases/latest', line: "cd '/Users/me/davandi' && git pull", then: 'Then restart Davandi.', skipped: false };
	const sent: unknown[] = [];
	vi.stubGlobal('fetch', async (path: string, init?: RequestInit) => {
		if (init?.method === 'PUT') {
			sent.push([path, JSON.parse(String(init.body))]);
			available.skipped = true;
		}
		return new Response(JSON.stringify(path === '/api/status' ? { ...status, updates: { on: true, checked_at: null, available } } : {}));
	});
	app.status = { ...status, updates: { on: true, checked_at: null, available } };
	page.url = new URL('http://localhost/schedule');
	inLayout();
	flushSync();
	const text = () => document.body.textContent!.replace(/\s+/g, ' ');
	expect(text()).toContain('Davandi 9.1.0 is out');
	expect(document.querySelector('a[href="/general"]')).toBeTruthy();
	[...document.querySelectorAll('button')].find((b) => b.textContent!.includes('skip this version'))!.click();
	await vi.waitFor(() => (flushSync(), expect(text()).not.toContain('Davandi 9.1.0 is out')));
	expect(sent).toEqual([['/api/updates', { skip: '9.1.0' }]]);

	// Settings keeps it, with the line and what comes after.
	const general = await show(General);
	expect(general).toContain('latest code on main');
	expect(general).toContain('changes since this release');
	expect(general.indexOf('Review the changes')).toBeGreaterThan(-1);
	expect(general.indexOf('Review the changes')).toBeLessThan(general.indexOf(available.line));
	expect(general).toContain("cd '/Users/me/davandi' && git pull");
	expect(general).toContain('Then restart Davandi.');
	expect(general).not.toContain('Skip this version');
	named('Look for new versions').click();
	await vi.waitFor(() => expect(sent).toHaveLength(2));
	expect(sent[1]).toEqual(['/api/updates', { on: false }]);
});

test('General shows only manual update instructions when the source folder is unknown', async () => {
	const available = {
		version: '9.1.0', current: '0.8.0', url: 'https://example.org/releases', line: null,
		then: 'Find the original Davandi source folder.', skipped: false
	};
	app.status = { ...status, updates: { ...status.updates, available } };
	const general = await show(General);
	expect(general).toContain(available.then);
	expect(general).not.toContain('Terminal');
	expect(named('Copy the update line')).toBeNull();
	expect(document.querySelector('a[href="https://example.org/releases"]')).toBeTruthy();
});

test('Create ends with a line for each agent, for this port and this data', async () => {
	page.url = new URL('http://localhost:4748/');
	app.status = { ...status, data_dir: '/tmp/Test Preview' };
	await show(Create);
	const cards = [...document.querySelectorAll('section[aria-label="Connect your agent"] > div')];
	expect(cards.map((c) => c.querySelector('h2')!.textContent)).toEqual(['Connect Claude', 'Connect Codex']);
	const from = "/usr/bin/env 'DAVANDI_DATA_DIR=/tmp/Test Preview' '/Users/me/my apps/davandi' mcp --agent";
	expect(cards.map((c) => c.querySelector('code')!.textContent)).toEqual([
		`claude mcp add --scope user davandi -- ${from} claude --start-on-use 4748`,
		`codex mcp add davandi -- ${from} codex --start-on-use 4748`
	]);
	const copied: string[] = [];
	vi.stubGlobal('navigator', { clipboard: { writeText: async (text: string) => void copied.push(text) } });
	named('Copy the Codex line').click();
	await vi.waitFor(() => (flushSync(), expect(named('Copied')).toBeTruthy()));
	expect(copied).toEqual([cards[1]!.querySelector('code')!.textContent]);
	vi.stubGlobal('navigator', window.navigator);
});

test('only Create opens Claude and Codex, with a prompt that the user sends', () => {
	inLayout();
	flushSync();
	const links = () => [...document.querySelectorAll<HTMLAnchorElement>('header a')];
	expect(links().map((a) => a.getAttribute('aria-label'))).toEqual(['Open in Claude', 'Open in Codex']);
	expect(links().map((a) => a.textContent!.trim())).toEqual(['Open in\u00a0Claude', 'Open in\u00a0Codex']);
	const [claude, codex] = links().map((a) => new URL(a.href));
	expect([claude!.href.split('?')[0], codex!.href.split('?')[0]]).toEqual(['claude://code/new', 'codex://new']);
	expect(claude!.searchParams.get('q')).toContain('with Davandi');
	expect(codex!.searchParams.get('prompt')).toBe(claude!.searchParams.get('q'));
	page.url = new URL('http://localhost/schedule');
	flushSync();
	expect(links()).toEqual([]);
});

// ---- Posting ----

const version = (id: number, more: Partial<Version> = {}): Version => ({
	id, platform: 'linkedin', format: 'post', title: '', text: 'Hello', comments: [], repo: '', tag: '', media: null,
	status: 'draft', due_at: null, approved: false, approved_in: null, approved_at: null, approved_words: null, problem: null, url: null, sent_at: null, file: null, ...more
});
const post = (more: Partial<Post> = {}): Post => ({ id: 1, author: null, created_at: '', updated_at: '', revision: 1, versions: [version(1)], ...more });

function connected(...platforms: string[]) {
	answers['/api/posting'] = {
		...rules, connected: platforms,
		accounts: Object.fromEntries(platforms.map((p) => [p, { key: p + '-key', name: 'Asha Rao', ends_at: null, renew_idle: true, problem: null }]))
	};
}

/** Davandi's side of the queue, as small as the editor needs it. `sent` is what the page asked for. */
function queue(...list: Post[]) {
	const sent: [string, string, any][] = [];
	const other = fetch;
	let ids = 100;
	const state = { list, refuse: 0 };
	vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
		const method = init?.method ?? 'GET';
		const [, kind, id, what] = url.split('?')[0]!.replace('/api', '').split('/');
		if (kind === 'approve') {
			sent.push([method, url, JSON.parse(String(init!.body))]);
			if (state.refuse) return Response.json({ error: 'Changed' }, { status: state.refuse });
			const ids = new Set(JSON.parse(String(init!.body)).map((item: { version: number }) => item.version));
			state.list = state.list.map((p) => ({ ...p, versions: p.versions.map((v) => (v.status === 'waiting' && ids.has(v.id) ? { ...v, status: 'scheduled' as const, approved: true, approved_in: 'Davandi' } : v)) }));
			return Response.json(state.list);
		}
		if (kind !== 'posts' && kind !== 'versions') return other(url, init);
		if (method === 'GET') return Response.json(state.list);
		const body = init?.body ? JSON.parse(String(init.body)) : null;
		sent.push([method, url, body]);
		if (state.refuse) return Response.json({ error: 'Changed' }, { status: state.refuse });
		let p = kind === 'posts' ? state.list.find((p) => p.id === Number(id)) : state.list.find((p) => p.versions.some((v) => v.id === Number(id)));
		p = structuredClone(p) ?? post({ id: ids++, revision: 0, versions: [] });
		if (kind === 'posts' && what === 'schedule') {
			for (const item of body.plans) Object.assign(p.versions.find((v) => v.id === item.version)!, { status: 'scheduled', due_at: item.at });
		} else if (kind === 'posts')
			for (const w of body.versions) {
				const old = p.versions.find((v) => v.platform === w.platform && v.format === w.format);
				if (old) Object.assign(old, w);
				else p.versions.push(version(ids++, w));
			}
		else {
			const v = p.versions.find((v) => v.id === Number(id))!;
			if (what === 'schedule' && method === 'PUT') Object.assign(v, { status: 'scheduled', due_at: body.at });
			else if (what === 'approve') v.status = 'scheduled';
			else if (what === 'schedule') Object.assign(v, { status: 'draft', due_at: null });
			else p.versions = p.versions.filter((o) => o !== v);
		}
		p.revision++;
		state.list = [p, ...state.list.filter((o) => o.id !== p.id)].filter((o) => o.versions.length);
		return Response.json(p.versions.length ? p : null);
	});
	return { sent, state };
}
const field = (name: string) => {
	const label = [...document.querySelectorAll('label')].find((l) => l.textContent === name);
	return label && (document.getElementById(label.htmlFor) as HTMLTextAreaElement);
};
const write = (name: string, text: string) => {
	const el = field(name)!;
	el.value = text;
	el.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
};
const press = (text: string) => {
	[...document.querySelectorAll('button')].filter((b) => (b.getAttribute('aria-label') ?? b.textContent?.trim()) === text).at(-1)!.click();
	flushSync();
};
const settled = (what: () => void) => vi.waitFor(() => (flushSync(), what()), 4000);
const preview = () => document.querySelector('[data-preview]')!;

async function create(address = '/') {
	page.url = new URL(address, 'http://localhost');
	history.replaceState(null, '', address);
	app.status = status;
	await show(Create);
	await settled(() => expect(preview()).toBeTruthy());
}

test('each platform shows the post its own way and can have its own text', async () => {
	const { sent } = queue();
	await create();
	expect([...document.querySelectorAll('[aria-label="Platform"] button')].map((b) => [b.getAttribute('aria-label'), b.textContent!.trim()])).toEqual(
		['GitHub', 'YouTube', 'LinkedIn', 'Threads', 'X', 'Bluesky', 'Instagram', 'Facebook'].map((n) => [n, ''])
	);
	write('Post', 'My post');
	expect(field('First comment')).toBeUndefined();
	press('Add a comment');
	press('Add another comment');
	write('Second comment', 'A comment');
	expect(preview().getAttribute('data-preview')).toBe('linkedin post');
	expect(preview().textContent).toContain('A comment');
	await settled(() => expect(sent).toHaveLength(1));
	expect(sent[0]).toMatchObject(['POST', '/api/posts', { versions: [{ platform: 'linkedin', format: 'post', text: 'My post', comments: ['', 'A comment'] }] }]);

	// Looking at another platform shows the same words there, and adds nothing yet.
	press('Threads');
	expect(preview().getAttribute('data-preview')).toBe('threads post');
	expect(preview().textContent).toContain('My post');
	expect(field('Post')!.value).toBe('My post');
	expect(field('Second comment')!.value).toBe('A comment');
	write('Post', 'This is over twenty characters');
	expect(document.body.textContent).toContain('10 too long');
	write('Post', 'Short');
	await settled(() => expect(sent).toHaveLength(2));
	expect(sent[1]![0]).toBe('PUT');
	expect(sent[1]![2].versions).toMatchObject([{ platform: 'threads', text: 'Short' }]);
	press('LinkedIn, in this post');
	expect(field('Post')!.value).toBe('My post');

	// Only what works on a platform is offered there.
	press('YouTube');
	expect(field('Description')).toBeTruthy();
	press('Short');
	expect(preview().getAttribute('data-preview')).toBe('youtube short');
	press('GitHub');
	expect(field('First comment')).toBeUndefined();
	expect(sent).toHaveLength(2);
	expect(location.search).toBe('?post=100');
});

test('scheduling saves first and uses the saved revision and the account on screen', async () => {
	connected('threads');
	const { sent } = queue();
	await create('/?on=threads');
	write('Post', 'Hi');
	const when = named('When the Threads post goes out') as HTMLInputElement;
	when.value = '2030-01-02T09:30';
	when.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
	press('Schedule');
	await settled(() => expect(document.body.textContent).toContain('Goes out Wed 2 Jan'));
	expect(sent.map(([m, u]) => m + ' ' + u)).toEqual(['POST /api/posts', 'PUT /api/versions/101/schedule']);
	expect(sent[1]![2]).toEqual({ at: new Date(2030, 0, 2, 9, 30).toISOString(), revision: 1, account: 'threads-key' });
	press('Unschedule');
	await settled(() => expect(sent.at(-1)!.slice(0, 2)).toEqual(['DELETE', '/api/versions/101/schedule']));

	press('Delete the Threads post');
	expect(document.querySelector('dialog[open]')?.textContent).toContain('gone for good');
	press('Keep it');
	expect(sent).toHaveLength(3);
	press('Delete the Threads post');
	press('Delete');
	await settled(() => expect(document.body.textContent).toContain('Drafts save as you type.'));
	expect(location.search).toBe('');
});

test("an agent's post waits, and the yes is for the text that was shown", async () => {
	connected('linkedin');
	const waiting = version(7, { text: '<img src=x onerror=alert(1)> **hi**', status: 'waiting', due_at: '2030-01-02T04:00:00Z' });
	const { sent } = queue(post({ id: 5, author: 'Claude', revision: 3, versions: [waiting] }));
	await create('/?post=5');
	await settled(() => expect(field('Post')!.value).toContain('<img'));
	expect(preview().querySelector('img')).toBeNull();
	expect(document.body.textContent).toContain('Claude planned it for');
	press('Approve');
	await settled(() => expect(document.body.textContent).toContain('Goes out'));
	expect(sent).toEqual([['POST', '/api/versions/7/approve', { revision: 3, account: 'linkedin-key' }]]);
});

test('a file on its way stays with its post when another one is opened', async () => {
	const { sent, state } = queue(post(), post({ id: 2, versions: [version(2, { text: 'Another post' })] }));
	const other = fetch;
	let arrive: (() => void) | undefined;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => url !== '/api/media' ? other(url, init)
		: new Promise((done) => { arrive = () => done(Response.json({ file: 'a.jpg' })); }));
	await create('/?post=1');
	const input = document.querySelector<HTMLInputElement>('input[type=file]')!;
	Object.defineProperty(input, 'files', { configurable: true, value: [new File(['x'], 'a.jpg', { type: 'image/jpeg' })] });
	input.dispatchEvent(new Event('change', { bubbles: true }));
	await settled(() => expect(arrive).toBeTruthy());
	page.url = new URL('http://localhost/?post=2');
	await settled(() => expect(field('Post')!.value).toBe('Another post'));
	state.list = state.list.map((p) => (p.id === 1 ? post({ revision: 7, versions: [version(1, { text: 'Changed by an agent' })] }) : p));
	await posts.read();
	arrive!();
	await settled(() => expect(sent).toHaveLength(1));
	expect(sent[0]).toMatchObject(['PUT', '/api/posts/1', { revision: 7, versions: [{ platform: 'linkedin', text: 'Changed by an agent', media: 'a.jpg' }] }]);
	expect(state.list.find((p) => p.id === 2)!.versions[0]!.media).toBeNull();
	expect(field('Post')!.value).toBe('Another post');
});

test('a failed autosave keeps the text in Create until retry succeeds', async () => {
	const { sent, state } = queue();
	state.refuse = 503;
	await create();
	write('Post', 'Keep my changes');
	await settled(() => expect(document.body.textContent).toContain('Couldn’t save'));
	press('New post');
	await Promise.resolve();
	expect(field('Post')!.value).toBe('Keep my changes');
	expect(sent).toHaveLength(1);
	state.refuse = 0;
	press('Retry');
	await settled(() => expect(document.body.textContent).toContain('Saved'));
	expect(state.list[0]!.versions[0]!.text).toBe('Keep my changes');
	press('New post');
	await settled(() => expect(field('Post')!.value).toBe(''));
});

test('unavailable destinations can be saved without offering to publish', async () => {
	queue(post({ versions: [version(1), version(2, { platform: 'youtube', format: 'video' }), version(3, { platform: 'github', format: 'release' })] }));
	await create('/?post=1');
	expect(document.querySelector('a[href="/linkedin"]')?.textContent?.trim()).toBe('Connect');
	expect(document.querySelector('a[href="/youtube?uploads"]')?.textContent?.trim()).toBe('Connect');
	expect(document.body.textContent).toContain('Draft only');
	expect(document.querySelector('input[type="datetime-local"]')).toBeNull();
	expect(document.querySelector('[aria-label^="Post the"]')).toBeNull();
});

test('Add platforms copies the visible text and preserves the preview', async () => {
	connected('threads', 'x', 'linkedin');
	const { sent } = queue();
	await create();
	write('Post', 'One idea');
	press('Add platforms');
	named('Add the Threads post').click();
	named('Add the X post').click();
	flushSync();
	press('Add selected');
	expect(preview().getAttribute('data-preview')).toBe('linkedin post');
	await settled(() => expect(sent).toHaveLength(1));
	expect(sent[0]![2].versions.map((v: Version) => [v.platform, v.text])).toEqual([['linkedin', 'One idea'], ['threads', 'One idea'], ['x', 'One idea']]);
});

const xAccounts = [
	{ name: 'Studio', key: 'one', problem: null, renew_idle: true, ends_at: null },
	{ name: 'Personal', key: 'two', problem: null, renew_idle: true, ends_at: null }
];

test('two X accounts require a deliberate choice and keep it when scheduling', async () => {
	answers['/api/posting'] = { ...rules, connected: ['x'], destinations: { x: xAccounts } };
	const { sent } = queue(post({ versions: [version(1, { platform: 'x' })] }));
	await create('/?post=1');
	const picker = named('Account for the X post') as HTMLSelectElement;
	expect(picker.value).toBe('');
	expect(document.querySelector('input[type="datetime-local"]')).toBeNull();
	picker.value = 'two';
	picker.dispatchEvent(new Event('change', { bubbles: true }));
	await settled(() => expect(sent[0]?.[2].versions[0].account).toBe('two'));
	await settled(() => expect(document.body.textContent).toContain('Saved'));
	press('Schedule');
	await settled(() => expect(sent[1]?.[2].account).toBe('two'));
});

test('a typed time stays when the post moves to the account of another brand', async () => {
	answers['/api/posting'] = { ...rules, connected: ['x'], destinations: { x: xAccounts }, brands: { one: 'Studio', two: 'Asha' } };
	const { sent } = queue(post({ versions: [version(1, { platform: 'x', account: 'one' })] }));
	await create('/?post=1');
	const say = (name: string, value: string) => {
		const input = named(name) as HTMLInputElement;
		input.value = value;
		input.dispatchEvent(new Event('change', { bubbles: true }));
		flushSync();
	};
	say('When the X post goes out', '2030-01-02T11:00');
	say('Posting as', 'Asha');
	await settled(() => expect(sent[0]?.[2].versions[0].account).toBe('two'));
	await settled(() => expect(document.body.textContent).toContain('Saved'));
	expect((named('When the X post goes out') as HTMLInputElement).value).toBe('2030-01-02T11:00');
});

test('a filtered calendar date keeps its account when composing and returning', async () => {
	answers['/api/posting'] = { ...rules, connected: ['x'], destinations: { x: xAccounts } };
	const { sent } = queue();
	await create('/?day=2034-04-09&on=x&account=two');
	write('Post', 'Calendar test');
	expect((named('Account for the X post') as HTMLSelectElement).value).toBe('two');
	expect(document.querySelector('a[href="/schedule?month=2034-04&account=two"]')).toBeTruthy();
	await settled(() => expect(sent[0]?.[2].versions[0].account).toBe('two'));
});

test('posting settings map different profiles to distinct X accounts', async () => {
	const setup = { ...rules, connected: ['x'], destinations: { x: xAccounts }, agent_accounts: { antigravity: { x: 'one' } } };
	answers['/api/posting'] = setup;
	page.url = new URL('http://localhost/posting?agent=codex');
	const original = fetch;
	const saved: any[] = [];
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (url !== '/api/posting/agents') return original(url, init);
		const body = JSON.parse(String(init?.body));
		saved.push(body);
		return Promise.resolve(Response.json({ ...setup, agent_accounts: body.assignments }));
	});
	app.status = status;
	await show(Posting);
	await settled(() => expect(named('Allow codex on X · Personal')).toBeTruthy());
	press('Allow codex on X · Personal');
	expect(saved).toHaveLength(0);
	press('Save assignments');
	await settled(() => expect(saved).toEqual([{ restricted: true, assignments: { antigravity: { x: 'one' }, codex: { x: 'two' } } }]));
	await settled(() => expect(document.body.textContent).not.toContain('Save assignments'));
	expect(named('Allow codex on X · Personal').getAttribute('aria-checked')).toBe('true');
	press('Allow codex on X · Studio');
	press('Save assignments');
	await settled(() => expect(saved[1].assignments).toEqual({ antigravity: { x: 'one' }, codex: { x: ['two', 'one'] } }));
});

test('an account gets its brand in settings, and Create offers the brands once there are two', async () => {
	const ended = { ...xAccounts[1]!, problem: 'X no longer accepts this login.' };
	const setup = { ...rules, connected: ['x'], destinations: { x: [xAccounts[0], ended] }, brands: { one: 'Asha Studio' } as Record<string, string> };
	answers['/api/posting'] = setup;
	const original = fetch;
	const saved: unknown[] = [];
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (url !== '/api/posting/brand') return original(url, init);
		const body = JSON.parse(String(init?.body));
		saved.push(body);
		if (body.brand.length > 40) return Promise.resolve(Response.json({ error: 'Write the brand in up to 40 characters.' }, { status: 400 }));
		setup.brands = { ...setup.brands, [body.account]: body.brand };
		return Promise.resolve(Response.json(setup));
	});
	queue();
	await create();
	expect(named('Posting as')).toBeNull();
	await show(Posting);
	const brand = (name: string) => field(`Brand of ${name} on X`) as unknown as HTMLInputElement;
	const say = (name: string, text: string) => {
		brand(name).value = text;
		brand(name).dispatchEvent(new Event('change', { bubbles: true }));
	};
	await settled(() => expect(brand('Studio').value).toBe('Asha Studio'));
	say('Studio', 'Asha Studio');
	say('Personal', 'x'.repeat(41));
	await settled(() => expect(document.body.textContent).toContain('up to 40 characters'));
	say('Personal', 'Asha Rao');
	await settled(() => expect(document.body.textContent).not.toContain('up to 40 characters'));
	expect(saved.slice(1)).toEqual([{ account: 'two', brand: 'Asha Rao' }]);
	expect([...document.querySelectorAll('datalist option')].map((o) => (o as HTMLOptionElement).value)).toEqual(['Asha Rao', 'Asha Studio']);
	await create();
	expect([...(named('Posting as') as HTMLSelectElement).options].map((o) => o.text)).toEqual(['Any brand', 'Asha Rao', 'Asha Studio']);
});

test('brands can be set as soon as there are two accounts, whatever their platforms', async () => {
	const [one, two] = xAccounts;
	answers['/api/posting'] = { ...rules, connected: ['x'], accounts: { x: one } };
	app.status = status;
	await show(Posting);
	await settled(() => expect(document.body.textContent).toContain('Most posts for one day'));
	expect(document.body.textContent).not.toContain('Brands');
	answers['/api/posting'] = { ...rules, connected: ['x', 'threads'], accounts: { x: one, threads: two } };
	await posts.read();
	await settled(() => expect(field('Brand of Personal on Threads')).toBeTruthy());
});

test('posting health sends only blocked sign-ins to General for review', async () => {
	const account = { platform: 'x', paused: false, pending: 0, scheduled: 0, assignments: [] };
	const blocked = 'macOS blocked this saved sign-in.';
	const text = await show(AccountHealth, { health: { paused: false, restricted: false, accounts: [
		{ ...account, ...xAccounts[0], ready: false, keychain_blocked: true, problem: blocked },
		{ ...account, ...xAccounts[1], ready: false, problem: 'Login expired.' },
		{ ...account, key: 'three', name: 'Team', ready: true, keychain_blocked: false, problem: null }
	] } });
	expect(text).toContain(blocked);
	expect(text).toContain('Login expired.');
	expect(text).toContain('Ready');
	expect(named('Review access for X · Studio').getAttribute('href')).toBe('/general');
	expect([...document.querySelectorAll('a')].map((a) => [a.textContent?.trim(), a.pathname])).toEqual([
		['Review access', '/general'], ['Check connection', '/x']
	]);
});

test('an open Posting page reflects access restored in the Mac dialog', async () => {
	const blocked = 'macOS blocked this saved sign-in.';
	const row = { ...xAccounts[0], platform: 'x', paused: false, pending: 0, scheduled: 2, assignments: [] };
	const posting = (denied: boolean) => ({ ...rules, health: {
		paused: false, restricted: false,
		accounts: [{ ...row, ready: !denied, keychain_blocked: denied, problem: denied ? blocked : null }]
	} });
	app.status = { ...status, keychain_blocked: [{ id: 'first', label: 'Example' }] };
	answers['/api/posting'] = posting(true);
	await show(Posting);
	await settled(() => expect(document.body.textContent).toContain(blocked));
	answers['/api/posting'] = posting(false);
	app.status = { ...status, keychain_blocked: [] };
	await settled(() => {
		expect(document.body.textContent).not.toContain(blocked);
		expect(document.body.textContent).toContain('2 scheduled');
	});
});

test('posting health names the exact account and keeps its pause across a queue resume', async () => {
	const health = {
		restricted: true, paused: false,
		accounts: xAccounts.map((a) => ({ ...a, platform: 'x', ready: true, paused: false, pending: 2,
			scheduled: 1, next_at: '2032-06-10T02:00:00Z', assignments: [{ profile: 'demo', week: { davandi: 3, outside: 1, limit: 5 } }] }))
	};
	const setup = { ...rules, connected: ['x'], destinations: { x: xAccounts }, health };
	answers['/api/posting'] = setup;
	const original = fetch;
	const saved: unknown[] = [];
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (url !== '/api/posting/pause') return original(url, init);
		const body = JSON.parse(String(init?.body));
		saved.push(body);
		if (body.scope === 'all') health.paused = body.paused;
		else health.accounts.find((a) => a.key === body.key)!.paused = body.paused;
		return Promise.resolve(Response.json(setup));
	});
	app.status = status;
	await show(Posting);
	await settled(() => expect(document.body.textContent).toContain('demo (4/5 this week)'));
	expect(document.body.textContent).toContain('2 awaiting approval');
	press('Pause X · Personal');
	await settled(() => expect(named('Resume X · Personal')).toBeTruthy());
	press('Pause queue');
	await settled(() => expect(document.body.textContent).toContain('All publishing paused'));
	press('Resume queue');
	await settled(() => expect(document.body.textContent).not.toContain('All publishing paused'));
	expect(named('Resume X · Personal')).toBeTruthy();
	expect(named('Pause X · Studio')).toBeTruthy();
	expect(saved).toEqual([{ scope: 'account', platform: 'x', key: 'two', paused: true }, { scope: 'all', paused: true }, { scope: 'all', paused: false }]);
});

test('a calendar date supplies one time for selected drafts with an optional override', async () => {
	connected('linkedin', 'threads');
	const { sent } = queue(post({ versions: [version(1), version(2, { platform: 'threads' })] }));
	await create('/?post=1&day=2030-01-02');
	expect((named('Shared posting time') as HTMLInputElement).value).toBe('2030-01-02T09:00');
	press('Set another time for the Threads post');
	const when = named('When the Threads post goes out') as HTMLInputElement;
	when.value = '2030-01-02T11:00';
	when.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
	press('Schedule selected');
	await settled(() => expect(sent).toHaveLength(1));
	await settled(() => expect(document.body.textContent).toContain('Scheduled for 2 accounts'));
	expect(document.querySelector('a[href="/schedule?month=2030-01"]')).toBeTruthy();
	expect(sent[0]).toEqual(['PUT', '/api/posts/1/schedule', { revision: 1, plans: [
		{ version: 1, at: new Date(2030, 0, 2, 9).toISOString(), account: 'linkedin-key' },
		{ version: 2, at: new Date(2030, 0, 2, 11).toISOString(), account: 'threads-key' }
	] }]);
});

test('an emptied shared time asks for one, and the page goes on working', async () => {
	connected('linkedin', 'threads');
	const { sent } = queue(post({ versions: [version(1), version(2, { platform: 'threads' })] }));
	await create('/?post=1&day=2030-01-02');
	const shared = named('Shared posting time') as HTMLInputElement;
	const say = (value: string) => {
		shared.value = value;
		shared.dispatchEvent(new Event('change', { bubbles: true }));
		flushSync();
	};
	say('');
	expect(named('Set another time for the Threads post').textContent!.trim()).toBe('Set another time');
	expect(document.body.textContent).toContain('Choose a future time');
	press('Schedule selected');
	expect(sent).toHaveLength(0);
	say('2030-01-02T10:00');
	expect(named('Set another time for the Threads post').textContent).toContain('10:00');
});

test('a yes in Create changes the count in the menu at once, and so does deleting', async () => {
	connected('linkedin', 'threads');
	const asks = { status: 'waiting' as const, due_at: '2030-01-02T04:00:00Z' };
	queue(post({ author: 'Claude', versions: [version(1, asks), version(2, { platform: 'threads', ...asks })] }));
	await create('/?post=1');
	app.status = { ...status, waiting: 2 };
	answers['/api/status'] = { ...status, waiting: 1 };
	press('Approve');
	await settled(() => expect(app.status?.waiting).toBe(1));
	answers['/api/status'] = { ...status, waiting: 0 };
	press('Delete the LinkedIn post');
	press('Delete');
	await settled(() => expect(app.status?.waiting).toBe(0));
});

test('past times explain the problem and offer a local reset', async () => {
	connected('linkedin');
	queue(post());
	await create('/?post=1');
	const when = named('When the LinkedIn post goes out') as HTMLInputElement;
	when.value = '2020-01-01T10:00';
	when.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
	expect(document.body.textContent).toContain('Choose a future time');
	press('Next hour');
	expect(Date.parse(when.value)).toBeGreaterThan(Date.now());
});

test('a single immediate request shows the destination and what approval does', async () => {
	connected('linkedin');
	const { sent } = queue(post({ versions: [version(7, { status: 'waiting' })] }));
	await show(Approve);
	await settled(() => expect(document.body.textContent).toContain('Sends immediately on approval'));
	expect(document.body.textContent).toContain('Asha Rao');
	press('Approve and send now');
	await settled(() => expect(sent).toEqual([['POST', '/api/versions/7/approve', { revision: 1, account: 'linkedin-key' }]]));
});

test('a recorded publication is only linked, an uncertain one requires checking', async () => {
	connected('linkedin', 'threads');
	queue(post({ versions: [
		version(1, { status: 'partly', sent_at: '2026-01-02T04:00:00Z', url: 'https://example.com/p' }),
		version(2, { platform: 'threads', status: 'failed' })
	] }));
	await create('/?post=1');
	expect(document.querySelector('a[href="https://example.com/p"]')).toBeTruthy();
	expect(document.querySelector('[aria-label^="Post the"]')).toBeNull();
	expect(document.body.textContent).toContain('I checked. It wasn’t published.');
});

test('when an agent changed the post meanwhile, the writer decides', async () => {
	const { sent, state } = queue(post({ id: 5, author: 'Codex', revision: 3 }));
	await create('/?post=5');
	await settled(() => expect(field('Post')!.value).toBe('Hello'));
	state.refuse = 409;
	write('Post', 'Mine');
	await settled(() => expect(document.body.textContent).toContain('Codex changed this post while you were writing'));
	state.refuse = 0;
	state.list = [post({ id: 5, author: 'Codex', revision: 9, versions: [version(1, { text: 'Theirs' })] })];
	press('Keep mine');
	await settled(() => expect(sent).toHaveLength(2));
	expect(sent[1]![2]).toMatchObject({ revision: 9, versions: [{ text: 'Mine' }] });
	expect(field('Post')!.value).toBe('Mine');
	expect(document.body.textContent).not.toContain('while you were writing');
});

test('the calendar filters two logins on the same platform and shows the time zone', async () => {
	answers['/api/posting'] = { ...rules, connected: ['x'], destinations: { x: xAccounts } };
	const due_at = new Date().toISOString();
	queue(...xAccounts.map(({ name, key }, i) => post({ id: i + 1, versions: [version(i + 1, { platform: 'x', account: key, status: 'scheduled', text: name, due_at })] })));
	await show(Schedule);
	await settled(() => expect(named('Filter calendar by account')).toBeTruthy());
	const filter = named('Filter calendar by account') as HTMLSelectElement;
	expect(document.querySelector('[title="Local time zone"]')?.textContent?.trim()).toBeTruthy();
	filter.value = 'two';
	filter.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
	expect(document.querySelector('ol a[href*="post=1"]')).toBeNull();
	expect(document.querySelector('ol a[href*="post=2"]')).toBeTruthy();
	expect(document.querySelector('ol a[href*="on=x&account=two"]')).toBeTruthy();
});

test('the calendar puts each version on its own day, on the reader\'s clock', async () => {
	const now = new Date();
	const at = new Date(now.getFullYear(), now.getMonth(), 15, 23, 30).toISOString();
	queue(post({ versions: [version(1, { status: 'scheduled', due_at: at }), version(2, { platform: 'threads', status: 'missed', due_at: at, problem: 'x' }), version(3, { platform: 'instagram' })] }));
	await show(Schedule);
	await settled(() => expect(document.querySelector('ol')).toBeTruthy());
	const cells = [...document.querySelectorAll('ol > li')].filter((l) => l.querySelector('a[href*="post="]'));
	expect(cells).toHaveLength(1);
	expect(cells[0]!.querySelector('time')!.textContent).toBe('15');
	const month = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
	expect([...cells[0]!.querySelectorAll('a[href*="post="]')].map((a) => a.getAttribute('href'))).toEqual([`/?post=1&on=linkedin&as=post&month=${month}`, `/?post=1&on=threads&as=post&month=${month}`]);
	expect(document.body.textContent).toContain('Needs you');
	expect(document.querySelectorAll('ol > li').length % 7).toBe(0);
	press('The month after');
	expect(document.querySelectorAll('ol a[href*="post="]')).toHaveLength(0);
	expect(document.querySelector('ol a[href^="/?day="]')).toBeTruthy();
});

test('a paused account blocks bulk approval but leaves the other account available', async () => {
	answers['/api/posting'] = {
		...rules, connected: ['x'], destinations: { x: xAccounts },
		health: { paused: false, accounts: [{ platform: 'x', key: 'two', paused: true }] }
	};
	const { sent } = queue(...xAccounts.map(({ key }, i) => post({ id: i + 1,
		versions: [version(i + 1, { platform: 'x', account: key, status: 'waiting' })] })));
	const text = await show(Approve);
	expect(text).toContain('Publishing paused');
	press('Approve all 2');
	expect(sent).toHaveLength(0);
	press('Approve and send now');
	await settled(() => expect(sent).toEqual([['POST', '/api/versions/1/approve', { revision: 1, account: 'one' }]]));
});

test('a month of posts can be read in full and approved with one press', async () => {
	connected('linkedin');
	const due = (d: number) => `2030-01-${String(d).padStart(2, '0')}T04:00:00Z`;
	const list = Array.from({ length: 30 }, (_, i) => 30 - i).map((d) => post({ id: d, author: 'Claude', revision: d + 1, versions: [version(100 + d, { text: `Day ${d}\n\nAll of it.`, comments: ['', `Link ${d}`], status: 'waiting', due_at: due(d) })] }));
	const state = queue(...list, post({ id: 77, versions: [version(7, { text: 'Mine', status: 'scheduled', due_at: due(3), approved: true })] }));
	const text = await show(Approve);
	expect(text).toContain('30 posts are waiting for your yes');
	expect(text).toContain('All of it.');
	expect(text).not.toContain('Mine');
	expect([...document.querySelectorAll('li p.whitespace-pre-wrap:not(.text-ink-2)')].slice(0, 2).map((p) => p.textContent)).toEqual(['Day 1\n\nAll of it.', 'Day 2\n\nAll of it.']);
	const press = (name: string) => [...document.querySelectorAll('button')].find((b) => b.textContent!.trim() === name)!.click();
	// Someone changed one meanwhile: nothing is approved.
	state.state.refuse = 409;
	press('Approve all 30');
	await settled(() => expect(document.body.textContent).toContain('nothing was approved'));
	state.state.refuse = 0;
	press('Approve all 30');
	await settled(() => expect(document.body.textContent).toContain('30 posts approved'));
	const [, , seen] = state.sent.at(-1)!;
	expect(seen).toHaveLength(30);
	expect(seen[0]).toEqual({ version: 101, revision: 2, account: 'linkedin-key' });
});

test('a yes is asked for every picture with its description, and for who can see a video', async () => {
	connected('linkedin', 'youtube');
	queue(post({ versions: [
		version(1, { status: 'waiting', media: 'a.jpg', alt: 'A bridge at dawn', more_pictures: [{ media: 'b.jpg', alt: '' }] }),
		version(2, { platform: 'youtube', format: 'video', title: 'Bridges', status: 'waiting', media: 'c.mp4', cover: 'd.jpg', visibility: 'unlisted', made_for_kids: false }),
		version(3, { platform: 'youtube', format: 'short', title: 'Dams', status: 'waiting', media: 'e.mp4' })
	] }));
	const text = await show(Approve);
	expect([...document.querySelectorAll('li img')].map((i) => i.getAttribute('src'))).toEqual(['a.jpg', 'b.jpg', 'd.jpg'].map((f) => '/api/media/' + f));
	expect(document.querySelector('li video')!.getAttribute('src')).toBe('/api/media/c.mp4');
	expect([...document.querySelectorAll('li a:has(img)')].map((a) => a.getAttribute('href')), 'each opens in full').toEqual(['/api/media/a.jpg', '/api/media/b.jpg']);
	expect(document.querySelector('li .object-cover'), 'nothing is cropped').toBeNull();
	for (const said of ['A bridge at dawn', 'No description', 'Unlisted · Anyone with the link can see the video.', 'Not made for children', 'Nobody chose who can see it', 'Nobody said whether it’s made for children']) expect(text).toContain(said);
});

test('filtered approvals include only explicitly matching versions, even on a shared post', async () => {
	connected('linkedin', 'threads');
	page.url = new URL('http://localhost/approve?account=threads-key');
	const target = (id: number) => version(id, { platform: 'threads', account: 'threads-key', status: 'waiting', text: 'Visible ' + id });
	const other = version(8, { account: 'linkedin-key', status: 'waiting', text: 'Other account' });
	const { sent, state } = queue(post({ versions: [target(7), other] }), post({ id: 2, versions: [target(9)] }));
	const text = await show(Approve);
	expect(text).toContain('Approve all 2');
	expect(text).not.toContain('Other account');
	press('Approve all 2');
	await settled(() => expect(document.body.textContent).toContain('2 posts approved'));
	expect(sent[0]).toEqual(['POST', '/api/approve?account=threads-key', [
		{ version: 7, revision: 1, account: 'threads-key' }, { version: 9, revision: 1, account: 'threads-key' }
	]]);
	expect(state.list[0]!.versions[1]!.status).toBe('waiting');
});

test('says where a post was approved, and asks once more before it goes out at once', async () => {
	connected('linkedin');
	const state = queue(post({ author: 'Claude', versions: [version(1, { status: 'scheduled', due_at: '2029-12-28T04:00:00Z', approved: true, approved_in: 'Claude', approved_at: '2026-12-27T10:00:00Z', approved_words: 'yes, go' })] }));
	history.replaceState(null, '', '/?post=1');
	page.url = new URL('http://localhost/?post=1');
	await show(Create);
	await settled(() => expect(document.body.textContent).toContain('Approved in Claude: “yes, go”'));
	named('Post the LinkedIn post now').click();
	await settled(() => expect(document.body.textContent).toContain('It goes out within a few seconds, as Asha Rao'));
	expect(state.sent).toEqual([]);
	[...document.querySelectorAll('button')].find((b) => b.textContent!.trim() === 'Post now')!.click();
	await settled(() => expect(state.sent.at(-1)!.slice(1)).toEqual(['/api/versions/1/schedule', { at: null, revision: 1, account: 'linkedin-key' }]));
});

test('the limits for agents are saved together', async () => {
	const asked: unknown[] = [];
	const answer = fetch;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (init?.method !== 'PUT') return answer(url);
		asked.push(JSON.parse(String(init.body)));
		return Promise.resolve(Response.json({ ...rules, ...(asked.at(-1) as object) }));
	});
	app.status = status;
	await show(Posting);
	await settled(() => expect(named('Most posts for one day')).toBeTruthy());
	const pick = named('Most posts for one day') as HTMLSelectElement;
	expect(pick.value).toBe('5');
	pick.value = '0';
	pick.dispatchEvent(new Event('change', { bubbles: true }));
	await settled(() => expect(asked).toHaveLength(1));
	expect(document.body.textContent).toContain("cannot verify them");
	named('Approve every post in Davandi').click();
	await settled(() => expect(document.body.textContent).toContain("A yes in chat isn't enough"));
	expect(asked).toEqual([{ only_here: false, daily_limit: null }, { only_here: true, daily_limit: null }]);
});

test('counts a text the way each platform does, and the way the program does', () => {
	for (const [text, want] of lengths as [string, number[]][]) expect([COUNT.units(text), COUNT.seen(text), COUNT.emoji_bytes(text), COUNT.weighted(text), COUNT.bytes(text)], text).toEqual(want);
	expect(COUNT.weighted('See https://a.dev/x?y=1, (http://b.io) http:// and httpx.')).toBe('See , () http:// and httpx.'.length + 46);
});

/** Answers writes to accounts, and remembers what was sent. */
function accounts(now: object) {
	const sent: [string, string, unknown][] = [];
	const state = { accounts: now, refuse: '' };
	const answer = fetch;
	vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
		if (url === '/api/posting') return Promise.resolve(Response.json({ ...rules, ...state, connected: Object.keys(state.accounts) }));
		if (!url.startsWith('/api/accounts/')) return answer(url);
		sent.push([init!.method!, url, init!.body ? JSON.parse(String(init!.body)) : null]);
		return Promise.resolve(state.refuse ? Response.json({ error: state.refuse }, { status: 400 }) : Response.json({}));
	});
	app.status = status;
	return { sent, state };
}

test('a token is pasted once, and a refused one says why', async () => {
	const { sent, state } = accounts({});
	const token = () => document.querySelector<HTMLInputElement>('input[type="password"]');
	await show(LinkedIn);
	await settled(() => expect(token()).toBeTruthy());
	expect(document.querySelectorAll('ol > li')).toHaveLength(3);
	const input = token()!;
	expect(input.labels![0]!.textContent).toBe('LinkedIn token');
	const paste = (t: string) => {
		input.value = t;
		input.dispatchEvent(new Event('input', { bubbles: true }));
		flushSync();
		press('Connect');
	};
	state.refuse = "LinkedIn doesn't accept this token.";
	paste('AQXwrong');
	await settled(() => expect(document.body.textContent).toContain("doesn't accept this token"));
	state.refuse = '';
	state.accounts = { linkedin: { key: 'demo', name: 'Asha Rao', ends_at: '2047-02-25T10:00:00Z', renew_idle: false, problem: null } };
	paste('AQXgood');
	await settled(() => expect(document.body.textContent).toContain('Asha Rao'));
	expect(sent).toEqual([['PUT', '/api/accounts/linkedin', { token: 'AQXwrong' }], ['PUT', '/api/accounts/linkedin', { token: 'AQXgood' }]]);
	expect(document.body.textContent).toContain('works until about 25 Feb');
	expect(token()).toBeNull();

	// A new token later needs the last step only, and the next look at Davandi doesn't close it.
	press('Connect again');
	expect(document.querySelectorAll('ol > li')).toHaveLength(1);
	await posts.read();
	flushSync();
	expect(document.querySelectorAll('ol > li')).toHaveLength(1);
	press('Disconnect');
	expect(document.querySelector('dialog[open]')?.textContent).toContain('Your drafts stay');
	state.accounts = {};
	[...document.querySelectorAll<HTMLElement>('dialog[open] button')].at(-1)!.click();
	await settled(() => expect(sent.at(-1)!.slice(0, 2)).toEqual(['DELETE', '/api/accounts/linkedin?account=demo']));
	await settled(() => expect(document.querySelectorAll('ol > li')).toHaveLength(3));
});

test('uploads to YouTube need the file from Google once, and nothing after that', async () => {
	const { sent, state } = accounts({});
	page.url = new URL('http://localhost:4747/youtube?uploads');
	await show(YouTubePage);
	await settled(() => expect(document.querySelectorAll('ol > li')).toHaveLength(3));
	expect(document.querySelector('input[type="file"]')).toBeTruthy();
	expect(document.body.textContent).toContain("It can't change or delete one");

	// A channel that is there knows the app already.
	state.accounts = { youtube: { key: 'channel', name: 'Asha builds', ends_at: null, renew_idle: false, problem: 'Google ended the sign-in.' } };
	await posts.read();
	await settled(() => expect(document.body.textContent).toContain('Asha builds needs to reconnect'));
	state.refuse = 'Turn the YouTube Data API on.';
	press('Sign in to Google');
	await settled(() => expect(document.body.textContent).toContain('Turn the YouTube Data API on.'));
	expect(sent).toEqual([['POST', '/api/accounts/youtube/sign-in', { account: 'channel' }]]);
});

test('X shows the exact callback address, and says what went wrong on the way back', async () => {
	accounts({});
	page.url = new URL('http://localhost:4747/x?sign-in=refused');
	await show(XPage);
	await settled(() => expect(document.querySelector('code')).toBeTruthy());
	expect(document.querySelector('code')!.textContent).toBe('http://127.0.0.1:4747/callback/x');
	expect(document.body.textContent).toContain("X didn't finish the sign-in");
	expect(document.body.textContent).toContain('X charges you for each post');
});

test('a login that has ended asks for a new one', async () => {
	accounts({ threads: { key: 'asha', name: '@asha', ends_at: null, renew_idle: true, problem: "Threads doesn't accept the login any more. Connect it again." } });
	await show(Threads);
	await settled(() => expect(document.body.textContent).toContain('@asha needs to reconnect'));
	expect(document.querySelectorAll('ol > li')).toHaveLength(1);
	press('Not now');
	await posts.read();
	flushSync();
	expect(document.querySelectorAll('ol > li')).toHaveLength(0);
});

test('an old Instagram story still opens, and a new one is not offered', async () => {
	const formats = () => [...document.querySelectorAll('[aria-label="Format"] button')].map((b) => b.textContent!.trim());
	queue(post({ id: 5, versions: [version(7, { platform: 'instagram', format: 'story', media: 'a.jpg' })] }));
	await create('/?post=5');
	await settled(() => expect(formats()).toEqual(['Post', 'Reel', 'Story']));
	press('New post');
	await settled(() => expect(formats()).toEqual(['Post', 'Reel']));
});

test('Instagram gets a picture from an address and a video from this computer', async () => {
	const { sent } = queue();
	await create('/?on=instagram');
	await settled(() => expect(field('Public picture address')).toBeTruthy());
	expect(document.body.textContent).not.toContain('Add a picture');
	write('Public picture address', 'https://example.com/hills.jpg');
	write('Description of the picture', 'Hills after rain');
	await settled(() => expect(preview().textContent).toContain('https://example.com/hills.jpg'));
	await settled(() => expect(sent.at(-1)?.[2].versions[0]).toMatchObject({ platform: 'instagram', format: 'post', image_url: 'https://example.com/hills.jpg', alt: 'Hills after rain', media: null }));
	press('Reel');
	await settled(() => expect(document.body.textContent).toContain('Add a video'));
	expect(field('Public picture address')).toBeFalsy();
});

test('a draft with a video opens Instagram on a reel', async () => {
	queue(post({ id: 5, versions: [version(7, { platform: 'youtube', format: 'short', title: 'Rain', media: 'rain.mp4' })] }));
	await create('/?post=5');
	named('Instagram').click();
	await settled(() => expect(preview().getAttribute('data-preview')).toBe('instagram reel'));
	expect(preview().querySelector('video')).toBeTruthy();
});

test('a post planned for after the token ends is said beside it', async () => {
	const planned = version(7, { status: 'scheduled', due_at: '2030-01-02T04:00:00Z' });
	queue(post({ id: 5, versions: [planned] }));
	answers['/api/posting'] = { ...rules, connected: ['linkedin'], accounts: { linkedin: { key: 'linkedin-key', name: 'A', ends_at: '2029-12-30T00:00:00Z', renew_idle: false, problem: null } } };
	await create('/?post=5');
	await settled(() => expect(document.body.textContent).toContain('before this goes out'));
});

test('Bluesky takes a handle and an app password, and nothing else', async () => {
	const { sent, state } = accounts({});
	await show(Bluesky);
	await settled(() => expect(document.querySelectorAll('ol > li')).toHaveLength(2));
	const [handle, password] = [...document.querySelectorAll('input')] as [HTMLInputElement, HTMLInputElement];
	expect(password.type).toBe('password');
	for (const [f, t] of [[handle, 'asha.bsky.social'], [password, 'abcd-efgh-ijkl-mnop']] as const) {
		f.value = t;
		f.dispatchEvent(new Event('input', { bubbles: true }));
	}
	flushSync();
	state.accounts = { bluesky: { name: '@asha.bsky.social', ends_at: null, renew_idle: false, problem: null } };
	press('Connect');
	await settled(() => expect(document.body.textContent).toContain('@asha.bsky.social'));
	expect(sent).toEqual([['PUT', '/api/accounts/bluesky', { user: 'asha.bsky.social', token: 'abcd-efgh-ijkl-mnop' }]]);
});

test('Instagram takes a name and a token, and asks less for the next account', async () => {
	const { sent, state } = accounts({});
	const steps = (folded = false) => [...document.querySelectorAll('ol > li')]
		.filter((l) => !!l.closest('details') === folded)
		.map((l) => l.textContent!.replace(/\s+/g, ' '));
	const checkAssets = (step: string) => {
		expect(step).toContain('Employee');
		expect(step).toContain('Assign assets');
		expect(step).toContain('both your Meta app and the Instagram account');
	};
	const checkToken = (step: string) => {
		for (const text of ['Generate token', 'Never', '60 days', 'reconnect before', 'instagram_basic', 'instagram_content_publish', 'instagram_manage_comments']) {
			expect(step).toContain(text);
		}
	};
	const first = { key: '1', name: '@asha', ends_at: null, renew_idle: false, problem: null };
	await show(Instagram);
	await settled(() => expect(steps()).toHaveLength(5));
	expect(document.body.textContent, 'a button there can end without a token').not.toContain('Unified login');
	expect(document.querySelector('a[href="https://business.facebook.com/settings"]')).not.toBeNull();
	checkAssets(steps()[3]!);
	checkToken(steps()[4]!);
	write('Instagram name', '@asha');
	write('Instagram token', 'EAA-made-up-token');
	state.accounts = { instagram: first };
	press('Connect');
	await settled(() => expect(steps()).toHaveLength(0));
	expect(sent).toEqual([['PUT', '/api/accounts/instagram', { user: '@asha', token: 'EAA-made-up-token' }]]);
	press('Add account');
	await settled(() => expect(steps()).toHaveLength(3));
	expect(steps()[0]).toContain('Instagram Tester');
	expect(steps()[1]).toContain('Choose the system user for Davandi');
	checkAssets(steps()[1]!);
	checkToken(steps()[2]!);
	expect(document.querySelector('details')?.textContent).toContain('its own Meta app and system user');
	expect(steps(true)[0]).toContain('Create App');
	expect(steps(true)[1]).toContain('Permissions and features');
	press('Not now');
	press('Connect again');
	await settled(() => expect(steps()).toHaveLength(1));
	expect(steps()[0]).toContain('Users → System users');
	checkToken(steps()[0]!);
	expect(document.querySelector('details')?.open).toBe(false);
	expect(document.querySelector('summary')?.textContent).toContain('No system user');
	checkAssets(steps(true)[3]!);
	expect(sent).toHaveLength(1);
});

test('Facebook takes a token, and the name of the Page when it is given', async () => {
	const { sent, state } = accounts({});
	const steps = () => document.querySelectorAll('ol > li').length;
	await show(Facebook);
	await settled(() => expect(steps()).toBe(5));
	expect(document.querySelector('a[href*="/apps/creation"]'), 'it shows a search page to someone signed out').toBeNull();
	write('Facebook token', 'EAA-made-up-token');
	state.accounts = { facebook: { key: '501', name: 'Asha Builds', ends_at: null, renew_idle: false, problem: null } };
	press('Connect');
	await settled(() => expect(steps()).toBe(0));
	expect(document.body.textContent).toContain('It works until you change your Facebook password.');
	press('Add account');
	await settled(() => expect(steps()).toBe(2));
	// The step that named them first isn't there any more.
	expect(document.body.textContent).toContain('pages_manage_posts');
	write('Facebook Page', ' Rao Studio ');
	write('Facebook token', 'EAA-made-up-token');
	press('Connect');
	await settled(() => expect(sent).toHaveLength(2));
	expect(sent).toEqual([
		['PUT', '/api/accounts/facebook', { token: 'EAA-made-up-token' }],
		['PUT', '/api/accounts/facebook', { token: 'EAA-made-up-token', organization: 'Rao Studio' }]
	]);
});

test('a Facebook post shows its pictures and its comments, and a reel its video', async () => {
	queue(post({ id: 5, versions: [version(7, { platform: 'facebook', text: 'Rain at last', media: 'a.jpg', alt: 'Hills', more_pictures: [{ media: 'b.jpg', alt: 'A lake' }], comments: ['More on my site'] })] }));
	await create('/?post=5');
	await settled(() => expect(preview().getAttribute('data-preview')).toBe('facebook post'));
	expect(preview().querySelectorAll('img')).toHaveLength(2);
	for (const words of ['Rain at last', 'More on my site', 'Share']) expect(preview().textContent).toContain(words);
	expect(preview().textContent).not.toContain('Your headline');
	press('Reel');
	await settled(() => expect(preview().getAttribute('data-preview')).toBe('facebook reel'));
});
